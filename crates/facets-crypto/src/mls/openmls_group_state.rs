use std::{
    collections::HashMap,
    io::{Cursor, Read},
    sync::RwLock,
};

use openmls::prelude::{MlsGroup, OpenMlsProvider};
use openmls_libcrux_crypto::CryptoProvider;
use openmls_memory_storage::MemoryStorage;
use openmls_traits::crypto::OpenMlsCrypto;
use openmls_traits::types::{
    AeadType, Ciphersuite, CryptoError, ExporterSecret, HashType, HpkeAeadType, HpkeCiphertext,
    HpkeConfig, HpkeKdfType, HpkeKemType, HpkeKeyPair, KemOutput, SignatureScheme,
};
use subtle::ConstantTimeEq;
use tls_codec::SecretVLBytes;
use tls_codec::Serialize as _;
use zeroize::Zeroizing;

use super::openmls::openmls_group_id_for_scope;
use crate::{
    validate_sync_scope_id, EnvelopeCryptoError, OpenMlsCanonicalGroupState, OpenMlsPersistedEpoch,
    SpaceDocumentEpochKey,
};

const PERSISTED_OPENMLS_STATE_VERSION: u8 = 4;
const EXPORTER_LABEL: &str = "facets-envelope";
const SPACE_DOCUMENT_EXPORTER_LABEL: &str = "facets-space-document-epoch-v1";
const EXPORTER_SECRET_LEN: usize = 32;
const STORAGE_ENTRY_LENGTH_PREFIX_BYTES: usize = 16;

pub struct ReloadedOpenMlsGroupState {
    provider: FacetsOpenMlsProvider,
    group: MlsGroup,
    scope_id: String,
}

impl ReloadedOpenMlsGroupState {
    pub fn group(&self) -> &MlsGroup {
        &self.group
    }

    pub(crate) fn provider(&self) -> &FacetsOpenMlsProvider {
        &self.provider
    }

    pub(crate) fn with_group_mut<T, Error>(
        &mut self,
        apply: impl FnOnce(&FacetsOpenMlsProvider, &mut MlsGroup) -> Result<T, Error>,
    ) -> Result<T, Error> {
        apply(&self.provider, &mut self.group)
    }

    pub fn exporter_secret_for_stream(
        &self,
        stream_id: &str,
    ) -> Result<Vec<u8>, EnvelopeCryptoError> {
        if stream_id.trim().is_empty() {
            return Err(EnvelopeCryptoError::EmptyStreamId);
        }

        self.group
            .export_secret(
                self.provider.crypto(),
                EXPORTER_LABEL,
                stream_id.as_bytes(),
                EXPORTER_SECRET_LEN,
            )
            .map_err(|error| {
                EnvelopeCryptoError::MlsInvalidSerializedGroupState(
                    crate::OpenMlsApplicationRejectionCode::crypto_stream_exporter_secret(error),
                )
            })
    }

    fn space_document_epoch_key(&self) -> Result<SpaceDocumentEpochKey, EnvelopeCryptoError> {
        validate_sync_scope_id(&self.scope_id).map_err(|error| {
            EnvelopeCryptoError::MlsEmptyScopeId(
                crate::EnvelopeShapeFailureSite::CryptoDocumentEpochScopeValidate.rejection(error),
            )
        })?;
        let epoch = self.group.epoch().as_u64();
        if epoch == 0 {
            return Err(EnvelopeCryptoError::InvalidEpoch);
        }
        let exporter_secret = self
            .group
            .export_secret(
                self.provider.crypto(),
                SPACE_DOCUMENT_EXPORTER_LABEL,
                self.scope_id.as_bytes(),
                EXPORTER_SECRET_LEN,
            )
            .map_err(|error| {
                EnvelopeCryptoError::MlsInvalidSerializedGroupState(
                    crate::OpenMlsApplicationRejectionCode::crypto_document_epoch_exporter_secret(
                        error,
                    ),
                )
            })?;
        SpaceDocumentEpochKey::derive_from_exporter_secret(&exporter_secret, &self.scope_id, epoch)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_document_epoch_key_derive(error),
                )
            })
    }
}

pub fn space_document_epoch_key_from_canonical_state(
    state: &OpenMlsCanonicalGroupState,
) -> Result<SpaceDocumentEpochKey, EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_canonical_state(state)?;
    if loaded.group().epoch().as_u64() != state.epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    loaded.space_document_epoch_key()
}

impl std::fmt::Debug for ReloadedOpenMlsGroupState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReloadedOpenMlsGroupState")
            .field("group_id", &self.group.group_id().as_slice())
            .field("epoch", &self.group.epoch().as_u64())
            .finish()
    }
}

pub(crate) struct FacetsOpenMlsProvider {
    crypto: FacetsOpenMlsCrypto,
    storage: MemoryStorage,
}

pub(crate) struct FacetsOpenMlsCrypto(CryptoProvider);

impl FacetsOpenMlsCrypto {
    fn new() -> Result<Self, CryptoError> {
        CryptoProvider::new().map(Self)
    }
}

fn refuse_malformed_x_wing_public_key(config: &HpkeConfig, pk_r: &[u8]) -> Result<(), CryptoError> {
    if config.0 == HpkeKemType::XWingKemDraft6 && pk_r.len() != FACETS_HPKE_PUBLIC_KEY_BYTES {
        return Err(CryptoError::InvalidPublicKey);
    }
    Ok(())
}

impl OpenMlsCrypto for FacetsOpenMlsCrypto {
    fn supports(&self, ciphersuite: Ciphersuite) -> Result<(), CryptoError> {
        self.0.supports(ciphersuite)
    }

    fn supported_ciphersuites(&self) -> Vec<Ciphersuite> {
        self.0.supported_ciphersuites()
    }

    fn hkdf_extract(
        &self,
        hash_type: HashType,
        salt: &[u8],
        ikm: &[u8],
    ) -> Result<SecretVLBytes, CryptoError> {
        self.0.hkdf_extract(hash_type, salt, ikm)
    }

    fn hmac(
        &self,
        hash_type: HashType,
        key: &[u8],
        message: &[u8],
    ) -> Result<SecretVLBytes, CryptoError> {
        self.0.hmac(hash_type, key, message)
    }

    fn hkdf_expand(
        &self,
        hash_type: HashType,
        prk: &[u8],
        info: &[u8],
        okm_len: usize,
    ) -> Result<SecretVLBytes, CryptoError> {
        self.0.hkdf_expand(hash_type, prk, info, okm_len)
    }

    fn hash(&self, hash_type: HashType, data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.0.hash(hash_type, data)
    }

    fn aead_encrypt(
        &self,
        alg: AeadType,
        key: &[u8],
        data: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.aead_encrypt(alg, key, data, nonce, aad)
    }

    fn aead_decrypt(
        &self,
        alg: AeadType,
        key: &[u8],
        ct_tag: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.aead_decrypt(alg, key, ct_tag, nonce, aad)
    }

    fn signature_key_gen(&self, alg: SignatureScheme) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
        self.0.signature_key_gen(alg)
    }

    fn verify_signature(
        &self,
        alg: SignatureScheme,
        data: &[u8],
        pk: &[u8],
        signature: &[u8],
    ) -> Result<(), CryptoError> {
        self.0.verify_signature(alg, data, pk, signature)
    }

    fn sign(&self, alg: SignatureScheme, data: &[u8], key: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.0.sign(alg, data, key)
    }

    fn hpke_seal(
        &self,
        config: HpkeConfig,
        pk_r: &[u8],
        info: &[u8],
        aad: &[u8],
        ptxt: &[u8],
    ) -> Result<HpkeCiphertext, CryptoError> {
        refuse_malformed_x_wing_public_key(&config, pk_r)?;
        self.0.hpke_seal(config, pk_r, info, aad, ptxt)
    }

    fn hpke_open(
        &self,
        config: HpkeConfig,
        input: &HpkeCiphertext,
        sk_r: &[u8],
        info: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.hpke_open(config, input, sk_r, info, aad)
    }

    fn hpke_setup_sender_and_export(
        &self,
        config: HpkeConfig,
        pk_r: &[u8],
        info: &[u8],
        exporter_context: &[u8],
        exporter_length: usize,
    ) -> Result<(KemOutput, ExporterSecret), CryptoError> {
        refuse_malformed_x_wing_public_key(&config, pk_r)?;
        self.0
            .hpke_setup_sender_and_export(config, pk_r, info, exporter_context, exporter_length)
    }

    fn hpke_setup_receiver_and_export(
        &self,
        config: HpkeConfig,
        enc: &[u8],
        sk_r: &[u8],
        info: &[u8],
        exporter_context: &[u8],
        exporter_length: usize,
    ) -> Result<ExporterSecret, CryptoError> {
        self.0.hpke_setup_receiver_and_export(
            config,
            enc,
            sk_r,
            info,
            exporter_context,
            exporter_length,
        )
    }

    fn derive_hpke_keypair(
        &self,
        config: HpkeConfig,
        ikm: &[u8],
    ) -> Result<HpkeKeyPair, CryptoError> {
        self.0.derive_hpke_keypair(config, ikm)
    }
}

impl FacetsOpenMlsProvider {
    pub(crate) fn new() -> Result<Self, EnvelopeCryptoError> {
        Self::from_storage(MemoryStorage::default())
    }

    fn from_storage(storage: MemoryStorage) -> Result<Self, EnvelopeCryptoError> {
        let crypto = FacetsOpenMlsCrypto::new().map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsCryptoFailureSite::CryptoProviderSeed.rejection(error),
            )
        })?;
        Ok(Self { crypto, storage })
    }
}

pub(crate) const FACETS_HPKE_PUBLIC_KEY_BYTES: usize = 1216;
pub(crate) const FACETS_HPKE_KEM_OUTPUT_BYTES: usize = 1120;

fn facets_hpke_config() -> HpkeConfig {
    HpkeConfig(
        HpkeKemType::XWingKemDraft6,
        HpkeKdfType::HkdfSha256,
        HpkeAeadType::AesGcm256,
    )
}

pub(crate) fn facets_hpke_key_pair(ikm: &[u8]) -> Result<HpkeKeyPair, CryptoError> {
    FacetsOpenMlsCrypto::new()?.derive_hpke_keypair(facets_hpke_config(), ikm)
}

pub(crate) fn facets_hpke_seal(
    public_key: &[u8],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<HpkeCiphertext, CryptoError> {
    FacetsOpenMlsCrypto::new()?.hpke_seal(facets_hpke_config(), public_key, info, aad, plaintext)
}

pub(crate) fn facets_hpke_open(
    ciphertext: &HpkeCiphertext,
    private_key: &[u8],
    info: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    FacetsOpenMlsCrypto::new()?.hpke_open(facets_hpke_config(), ciphertext, private_key, info, aad)
}

pub(crate) fn serialize_openmls_provider_storage(
    provider: &impl OpenMlsProvider<StorageProvider = MemoryStorage>,
) -> Result<Zeroizing<Vec<u8>>, EnvelopeCryptoError> {
    serialize_memory_storage(&[], provider.storage())
}

pub(crate) fn load_openmls_provider_from_serialized_storage(
    serialized_storage: &[u8],
) -> Result<FacetsOpenMlsProvider, EnvelopeCryptoError> {
    if serialized_storage.is_empty() {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }
    FacetsOpenMlsProvider::from_storage(deserialize_memory_storage(serialized_storage)?)
}

impl openmls_traits::OpenMlsProvider for FacetsOpenMlsProvider {
    type CryptoProvider = FacetsOpenMlsCrypto;
    type RandProvider = CryptoProvider;
    type StorageProvider = MemoryStorage;

    fn storage(&self) -> &Self::StorageProvider {
        &self.storage
    }

    fn crypto(&self) -> &Self::CryptoProvider {
        &self.crypto
    }

    fn rand(&self) -> &Self::RandProvider {
        &self.crypto.0
    }
}

pub(crate) fn persist_openmls_group_state(
    scope_id: &str,
    provider: &impl OpenMlsProvider<StorageProvider = MemoryStorage>,
) -> Result<Zeroizing<Vec<u8>>, EnvelopeCryptoError> {
    validate_sync_scope_id(scope_id).map_err(|error| {
        EnvelopeCryptoError::MlsEmptyScopeId(
            crate::EnvelopeShapeFailureSite::CryptoPersistScopeValidate.rejection(error),
        )
    })?;
    serialize_memory_storage(&[PERSISTED_OPENMLS_STATE_VERSION], provider.storage())
}

fn push_within_capacity(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), EnvelopeCryptoError> {
    if out.capacity() - out.len() < bytes.len() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    out.extend_from_slice(bytes);
    Ok(())
}

pub fn load_openmls_group_from_persisted_epoch(
    epoch: &OpenMlsPersistedEpoch,
) -> Result<ReloadedOpenMlsGroupState, EnvelopeCryptoError> {
    validate_epoch_shape(epoch)?;

    let loaded =
        load_openmls_group_from_serialized_state(&epoch.scope_id, &epoch.serialized_group_state)?;
    validate_reloaded_group_for_persisted_epoch(&loaded, epoch)?;
    Ok(loaded)
}

pub fn load_openmls_group_from_canonical_state(
    state: &OpenMlsCanonicalGroupState,
) -> Result<ReloadedOpenMlsGroupState, EnvelopeCryptoError> {
    validate_openmls_canonical_group_state_shape(state)?;
    load_openmls_group_from_serialized_state(&state.scope_id, &state.serialized_group_state)
}

fn load_openmls_group_from_serialized_state(
    scope_id: &str,
    serialized_group_state: &[u8],
) -> Result<ReloadedOpenMlsGroupState, EnvelopeCryptoError> {
    let Some((&PERSISTED_OPENMLS_STATE_VERSION, storage_snapshot)) =
        serialized_group_state.split_first()
    else {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    };
    if validate_sync_scope_id(scope_id).is_err() || storage_snapshot.is_empty() {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }

    let storage = deserialize_memory_storage(storage_snapshot)?;
    let provider = FacetsOpenMlsProvider::from_storage(storage)?;
    let group = MlsGroup::load(provider.storage(), &openmls_group_id_for_scope(scope_id))
        .map_err(|error| {
            EnvelopeCryptoError::MlsInvalidSerializedGroupState(
                crate::OpenMlsMemoryStorageFailureSite::CryptoPersistedMlsGroupLoad
                    .rejection(error),
            )
        })?
        .filter(|group| group.ciphersuite() == super::openmls::FACETS_OPENMLS_CIPHERSUITE)
        .ok_or(EnvelopeCryptoError::InvalidSerializedGroupState)?;

    Ok(ReloadedOpenMlsGroupState {
        provider,
        group,
        scope_id: scope_id.to_string(),
    })
}

pub fn validate_openmls_canonical_group_state(
    state: &OpenMlsCanonicalGroupState,
) -> Result<(), EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_canonical_state(state)?;
    if loaded.group().epoch().as_u64() != state.epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }

    Ok(())
}

pub fn validate_openmls_persisted_epoch(
    epoch: &OpenMlsPersistedEpoch,
) -> Result<(), EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_persisted_epoch(epoch)?;
    validate_reloaded_group_for_persisted_epoch(&loaded, epoch)
}

fn validate_reloaded_group_for_persisted_epoch(
    loaded: &ReloadedOpenMlsGroupState,
    epoch: &OpenMlsPersistedEpoch,
) -> Result<(), EnvelopeCryptoError> {
    if loaded.group().epoch().as_u64() != epoch.epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }

    let derived_exporter = loaded.exporter_secret_for_stream(&epoch.stream_id)?;
    if !bool::from(
        derived_exporter
            .as_slice()
            .ct_eq(epoch.exporter_secret.expose_bytes()),
    ) {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }

    Ok(())
}

pub fn openmls_persisted_epoch_contains_member_signature_key(
    epoch: &OpenMlsPersistedEpoch,
    expected_signature_key: &[u8],
) -> Result<bool, EnvelopeCryptoError> {
    if expected_signature_key.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let loaded = load_openmls_group_from_persisted_epoch(epoch)?;
    let contains_member = loaded
        .group()
        .members()
        .any(|member| member.signature_key.as_slice() == expected_signature_key);
    Ok(contains_member)
}

pub fn openmls_member_leaf_hpke_public_key(
    epoch: &OpenMlsPersistedEpoch,
    expected_signature_key: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    if expected_signature_key.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let loaded = load_openmls_group_from_persisted_epoch(epoch)?;
    let encryption_key = loaded
        .group()
        .members()
        .find(|member| member.signature_key.as_slice() == expected_signature_key)
        .map(|member| member.encryption_key)
        .ok_or(EnvelopeCryptoError::ParticipantNotGranted);
    encryption_key?.tls_serialize_detached().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoMemberHpkeKeyEncode.rejection(error),
        )
    })
}

pub fn openmls_own_leaf_hpke_public_key(
    epoch: &OpenMlsPersistedEpoch,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_persisted_epoch(epoch)?;
    loaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?
        .encryption_key()
        .tls_serialize_detached()
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoOwnHpkeKeyEncode.rejection(error),
            )
        })
}

#[derive(tls_codec::TlsDeserialize, tls_codec::TlsSize)]
struct StoredOpenMlsLeafSignatureKeyPair {
    private: Vec<u8>,
    public: Vec<u8>,
    signature_scheme: u16,
}

fn stored_leaf_signature_key_pair_encoding_failed(_: tls_codec::Error) -> EnvelopeCryptoError {
    EnvelopeCryptoError::OpenMlsLifecycleFailed
}

impl Drop for StoredOpenMlsLeafSignatureKeyPair {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.private);
    }
}

pub fn openmls_own_leaf_signer(
    epoch: &OpenMlsPersistedEpoch,
) -> Result<crate::OpenMlsDeviceSigningKeyPair, EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_persisted_epoch(epoch)?;
    let own_signature_key = loaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?
        .signature_key()
        .as_slice()
        .to_vec();
    let stored = openmls_basic_credential::SignatureKeyPair::read(
        loaded.provider().storage(),
        &own_signature_key,
        loaded.group().ciphersuite().signature_algorithm(),
    )
    .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
    let encoded = Zeroizing::new(
        stored
            .tls_serialize_detached()
            .map_err(stored_leaf_signature_key_pair_encoding_failed)?,
    );
    let mut reader = encoded.as_slice();
    let mut decoded =
        <StoredOpenMlsLeafSignatureKeyPair as tls_codec::Deserialize>::tls_deserialize(&mut reader)
            .map_err(stored_leaf_signature_key_pair_encoding_failed)?;
    if !reader.is_empty() || decoded.public != own_signature_key {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    crate::openmls_device_signing_key_pair_from_bytes(
        Zeroizing::new(std::mem::take(&mut decoded.private)),
        std::mem::take(&mut decoded.public),
    )
}

pub(crate) fn validate_openmls_canonical_group_state_shape(
    state: &OpenMlsCanonicalGroupState,
) -> Result<(), EnvelopeCryptoError> {
    if state.scope_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyScopeId);
    }
    if state.epoch == 0 {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    if state.serialized_group_state.is_empty() {
        return Err(EnvelopeCryptoError::EmptySerializedGroupState);
    }

    Ok(())
}

pub(crate) fn validate_epoch_shape(
    epoch: &OpenMlsPersistedEpoch,
) -> Result<(), EnvelopeCryptoError> {
    if epoch.scope_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyScopeId);
    }
    if epoch.stream_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyStreamId);
    }
    if epoch.epoch == 0 {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    if epoch.serialized_group_state.is_empty() {
        return Err(EnvelopeCryptoError::EmptySerializedGroupState);
    }
    if epoch.exporter_secret.expose_bytes().len() != EXPORTER_SECRET_LEN {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    Ok(())
}

fn serialize_memory_storage(
    leading: &[u8],
    storage: &MemoryStorage,
) -> Result<Zeroizing<Vec<u8>>, EnvelopeCryptoError> {
    let values = storage
        .values
        .read()
        .expect("MemoryStorage lock poisoned while serializing persisted OpenMLS state");
    let exact_len = values
        .iter()
        .fold(leading.len() + size_of::<u64>(), |len, (key, value)| {
            len + STORAGE_ENTRY_LENGTH_PREFIX_BYTES + key.len() + value.len()
        });
    let mut bytes = Zeroizing::new(Vec::with_capacity(exact_len));
    push_within_capacity(&mut bytes, leading)?;
    push_within_capacity(&mut bytes, &(values.len() as u64).to_be_bytes())?;

    for (key, value) in values.iter() {
        push_within_capacity(&mut bytes, &(key.len() as u64).to_be_bytes())?;
        push_within_capacity(&mut bytes, &(value.len() as u64).to_be_bytes())?;
        push_within_capacity(&mut bytes, key)?;
        push_within_capacity(&mut bytes, value)?;
    }

    Ok(bytes)
}

fn deserialize_memory_storage(bytes: &[u8]) -> Result<MemoryStorage, EnvelopeCryptoError> {
    let mut reader = Cursor::new(bytes);
    let count = read_len(&mut reader)?;
    if count > remaining_bytes(&reader)? / STORAGE_ENTRY_LENGTH_PREFIX_BYTES {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }
    let mut values = HashMap::new();

    for _ in 0..count {
        let key_len = read_len(&mut reader)?;
        let value_len = read_len(&mut reader)?;
        let key = read_bytes(&mut reader, key_len)?;
        let value = read_bytes(&mut reader, value_len)?;
        values.insert(key, value);
    }

    if reader.position() != bytes.len() as u64 {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }

    Ok(MemoryStorage {
        values: RwLock::new(values),
    })
}

fn read_u64(reader: &mut Cursor<&[u8]>) -> Result<u64, EnvelopeCryptoError> {
    let mut bytes = [0_u8; 8];
    reader.read_exact(&mut bytes).map_err(|error| {
        EnvelopeCryptoError::MlsInvalidSerializedGroupState(
            crate::OpenMlsApplicationRejectionCode::crypto_persisted_storage_u64_read(error),
        )
    })?;
    Ok(u64::from_be_bytes(bytes))
}

fn read_len(reader: &mut Cursor<&[u8]>) -> Result<usize, EnvelopeCryptoError> {
    usize::try_from(read_u64(reader)?).map_err(|std::num::TryFromIntError { .. }| {
        EnvelopeCryptoError::InvalidSerializedGroupState
    })
}

fn remaining_bytes(reader: &Cursor<&[u8]>) -> Result<usize, EnvelopeCryptoError> {
    let position =
        usize::try_from(reader.position()).map_err(|std::num::TryFromIntError { .. }| {
            EnvelopeCryptoError::InvalidSerializedGroupState
        })?;
    reader
        .get_ref()
        .len()
        .checked_sub(position)
        .ok_or(EnvelopeCryptoError::InvalidSerializedGroupState)
}

fn read_bytes(reader: &mut Cursor<&[u8]>, len: usize) -> Result<Vec<u8>, EnvelopeCryptoError> {
    if len > remaining_bytes(reader)? {
        return Err(EnvelopeCryptoError::InvalidSerializedGroupState);
    }
    let mut bytes = vec![0_u8; len];
    reader.read_exact(&mut bytes).map_err(|error| {
        EnvelopeCryptoError::MlsInvalidSerializedGroupState(
            crate::OpenMlsApplicationRejectionCode::crypto_persisted_storage_value_read(error),
        )
    })?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_x_wing_kem_beneath_facets_hpke_matches_the_draft_06_vectors() {
        let vectors: Vec<HashMap<String, String>> =
            serde_json::from_str(include_str!("fixtures/xwing-draft06-vectors.json"))
                .expect("vectors");
        let hex = |vector: &HashMap<String, String>, field: &str| {
            data_encoding::HEXLOWER
                .decode(vector[field].as_bytes())
                .expect("hex")
        };
        assert_eq!(vectors.len(), 3);
        for vector in &vectors {
            let (private_key, public_key) = libcrux_kem::key_gen_derand(
                libcrux_kem::Algorithm::XWingKemDraft06,
                &hex(vector, "seed"),
            )
            .expect("key generation from the vector seed");
            assert_eq!(public_key.encode(), hex(vector, "pk"));
            assert_eq!(public_key.encode().len(), FACETS_HPKE_PUBLIC_KEY_BYTES);
            let ciphertext = hex(vector, "ct");
            assert_eq!(ciphertext.len(), FACETS_HPKE_KEM_OUTPUT_BYTES);
            let shared_secret =
                libcrux_kem::Ct::decode(libcrux_kem::Algorithm::XWingKemDraft06, &ciphertext)
                    .expect("vector ciphertext")
                    .decapsulate(&private_key)
                    .expect("decapsulation");
            assert_eq!(shared_secret.encode(), hex(vector, "ss"));
        }
    }

    #[test]
    fn classical_key_packages_and_stored_classical_groups_are_refused() {
        use openmls::prelude::{
            BasicCredential, Ciphersuite, CredentialWithKey, KeyPackage, MlsGroupCreateConfig,
        };
        let classical = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;
        let provider = FacetsOpenMlsProvider::new().expect("provider");
        let signer =
            openmls_basic_credential::SignatureKeyPair::new(classical.signature_algorithm())
                .expect("signer");
        signer.store(provider.storage()).expect("store signer");
        let credential = CredentialWithKey {
            credential: BasicCredential::new(b"classical-device".to_vec()).into(),
            signature_key: signer.public().into(),
        };
        let key_package = KeyPackage::builder()
            .build(classical, &provider, &signer, credential.clone())
            .expect("a classical key package builds")
            .key_package()
            .tls_serialize_detached()
            .expect("encode");
        assert_eq!(
            crate::openmls_key_package_terms(&key_package),
            Err(EnvelopeCryptoError::InvalidKeyPackageBinding)
        );
        let scope_id = "space-classical";
        MlsGroup::new_with_group_id(
            &provider,
            &signer,
            &MlsGroupCreateConfig::builder()
                .ciphersuite(classical)
                .build(),
            openmls_group_id_for_scope(scope_id),
            credential,
        )
        .expect("a classical group builds");
        let persisted = persist_openmls_group_state(scope_id, &provider).expect("persist");
        assert_eq!(
            load_openmls_group_from_serialized_state(scope_id, &persisted).map(|_| ()),
            Err(EnvelopeCryptoError::InvalidSerializedGroupState)
        );
    }

    #[test]
    fn facets_hpke_seals_to_an_x_wing_key_and_refuses_a_changed_message() {
        let key_pair = facets_hpke_key_pair(&[9; 32]).expect("key pair");
        assert_eq!(key_pair.public.len(), FACETS_HPKE_PUBLIC_KEY_BYTES);
        assert_eq!(
            facets_hpke_key_pair(&[9; 32])
                .expect("same key pair")
                .public,
            key_pair.public,
            "the key pair is a function of its seed"
        );
        let mut sealed =
            facets_hpke_seal(&key_pair.public, b"info", b"aad", b"plaintext").expect("seal");
        assert_eq!(
            sealed.kem_output.as_slice().len(),
            FACETS_HPKE_KEM_OUTPUT_BYTES
        );
        assert_eq!(
            facets_hpke_open(&sealed, key_pair.private.as_ref(), b"info", b"aad").expect("open"),
            b"plaintext"
        );
        assert!(facets_hpke_open(&sealed, key_pair.private.as_ref(), b"info", b"other").is_err());
        let mut kem_output = sealed.kem_output.as_slice().to_vec();
        kem_output[0] ^= 1;
        sealed.kem_output = kem_output.into();
        assert!(facets_hpke_open(&sealed, key_pair.private.as_ref(), b"info", b"aad").is_err());
        let crypto = FacetsOpenMlsCrypto::new().expect("crypto");
        for length in [0, 32, 1183, 1215, 1217] {
            let malformed = vec![7; length];
            assert_eq!(
                facets_hpke_seal(&malformed, b"info", b"aad", b"plaintext").map(|_| ()),
                Err(CryptoError::InvalidPublicKey),
                "a {length}-byte key is refused before the KEM reads it"
            );
            assert_eq!(
                crypto
                    .hpke_setup_sender_and_export(
                        facets_hpke_config(),
                        &malformed,
                        b"info",
                        b"",
                        32
                    )
                    .map(|_| ()),
                Err(CryptoError::InvalidPublicKey),
                "a {length}-byte key is refused on the OpenMLS export path"
            );
        }
    }

    #[test]
    fn provider_state_serializes_into_one_exact_allocation_and_round_trips() {
        let values = (0_u8..64)
            .map(|index| {
                (
                    vec![index; 7],
                    vec![index ^ 0xa5; 1 + usize::from(index) * 3],
                )
            })
            .collect::<HashMap<_, _>>();
        let storage = MemoryStorage {
            values: RwLock::new(values.clone()),
        };

        let bytes = serialize_memory_storage(&[], &storage).expect("serialize provider state");

        assert_eq!(
            bytes.capacity(),
            bytes.len(),
            "serialize_memory_storage must not reallocate its output buffer"
        );
        let restored = deserialize_memory_storage(&bytes).expect("deserialize provider state");
        assert_eq!(
            *restored.values.read().expect("restored storage lock"),
            values
        );
    }

    #[test]
    fn persisted_group_state_is_the_version_byte_then_the_storage_snapshot_in_one_allocation() {
        let storage = MemoryStorage {
            values: RwLock::new(HashMap::from([(vec![0xaa, 0xbb], vec![0xcc])])),
        };

        let encoded = serialize_memory_storage(&[PERSISTED_OPENMLS_STATE_VERSION], &storage)
            .expect("encode persisted group state");

        assert_eq!(
            *encoded,
            [
                &[PERSISTED_OPENMLS_STATE_VERSION][..],
                &1_u64.to_be_bytes(),
                &2_u64.to_be_bytes(),
                &1_u64.to_be_bytes(),
                &[0xaa, 0xbb, 0xcc],
            ]
            .concat()
        );
        assert_eq!(encoded.capacity(), encoded.len());
    }

    #[test]
    fn persisted_group_state_refuses_other_versions_and_an_empty_snapshot() {
        let snapshot = serialize_memory_storage(
            &[],
            &MemoryStorage {
                values: RwLock::new(HashMap::from([(vec![1], vec![2])])),
            },
        )
        .expect("encode storage snapshot");
        for state in [
            Vec::new(),
            vec![PERSISTED_OPENMLS_STATE_VERSION],
            [&[2_u8][..], snapshot.as_slice()].concat(),
            br#"{"version":2,"scope_id":"scope-a","group_id":[1],"storage_snapshot":[1]}"#.to_vec(),
        ] {
            assert_eq!(
                load_openmls_group_from_serialized_state("scope-a", &state).err(),
                Some(EnvelopeCryptoError::InvalidSerializedGroupState)
            );
        }
    }

    #[test]
    fn a_short_presize_refuses_to_grow_the_buffer() {
        let mut out = Vec::with_capacity(3);
        push_within_capacity(&mut out, b"ab").expect("fits the presize");
        let allocation = (out.as_ptr(), out.capacity());
        assert!(push_within_capacity(&mut out, b"cd").is_err());
        assert_eq!((out.as_ptr(), out.capacity()), allocation);
        assert_eq!(out, b"ab");
    }
}
