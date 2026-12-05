use openmls::{
    framing::errors::MessageDecryptionError,
    prelude::{
        BasicCredential, Capabilities, Ciphersuite, Credential, CredentialType, CredentialWithKey,
        ExtensionType, GroupId, KeyPackage, KeyPackageBundle, KeyPackageIn, LeafNodeParameters,
        Lifetime, MlsGroup, MlsGroupCreateConfig, MlsGroupJoinConfig, MlsMessageBodyIn,
        MlsMessageIn, OpenMlsProvider, ProcessMessageError, ProcessedMessageContent, Proposal,
        ProtocolVersion, Sender, SenderRatchetConfiguration, StagedCommit, StagedWelcome,
        ValidationError, WelcomeError, PURE_CIPHERTEXT_WIRE_FORMAT_POLICY,
    },
};
use openmls_basic_credential::SignatureKeyPair;
use subtle::ConstantTimeEq;
use tls_codec::{Deserialize as TlsDeserialize, Serialize as TlsSerialize};
use zeroize::{Zeroize, Zeroizing};

use crate::EnvelopeCryptoError;
use crate::{
    encode_facets_mls_credential_chain, unverified_identity_from_facets_mls_credential_chain,
    verify_facets_mls_credential_chain, FacetsMlsCertificateError, FacetsMlsCredentialChain,
    FacetsMlsCredentialChainValidationContext, UnverifiedFacetsMlsCredentialIdentity,
    FACETS_MLS_CREDENTIAL_TYPE_ID,
};

pub const FACETS_OPENMLS_OUT_OF_ORDER_TOLERANCE: u32 = 10;
pub const FACETS_OPENMLS_MAXIMUM_FORWARD_DISTANCE: u32 = 1000;
pub(crate) const FACETS_OPENMLS_PADDING_SIZE: usize = 256;
use super::{
    openmls_epoch_advance::{verified_openmls_epoch_advance, OpenMlsVerifiedEpochAdvance},
    openmls_group_state::{
        load_openmls_provider_from_serialized_storage, persist_openmls_group_state,
        serialize_openmls_provider_storage, FacetsOpenMlsProvider,
    },
};
use crate::OpenMlsDeviceSigningKeyPair;

pub struct OpenMlsExporterSecret {
    bytes: Vec<u8>,
}

impl OpenMlsExporterSecret {
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, EnvelopeCryptoError> {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(EnvelopeCryptoError::EmptyKeyMaterial);
        }

        Ok(Self { bytes })
    }

    pub fn expose_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn constant_time_eq(&self, other: &Self) -> bool {
        self.bytes.ct_eq(&other.bytes).into()
    }

    #[cfg(test)]
    pub(crate) fn empty_for_test() -> Self {
        Self { bytes: Vec::new() }
    }
}

impl PartialEq for OpenMlsExporterSecret {
    fn eq(&self, other: &Self) -> bool {
        self.constant_time_eq(other)
    }
}

impl Eq for OpenMlsExporterSecret {}

impl Drop for OpenMlsExporterSecret {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}

impl std::fmt::Debug for OpenMlsExporterSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsExporterSecret")
            .field("bytes", &"redacted")
            .finish()
    }
}

pub struct OpenMlsPersistedEpoch {
    pub scope_id: String,
    pub stream_id: String,
    pub epoch: u64,
    pub serialized_group_state: Zeroizing<Vec<u8>>,
    pub exporter_secret: OpenMlsExporterSecret,
}

impl OpenMlsPersistedEpoch {
    pub fn copy_for_epoch_transition(&self) -> Self {
        Self {
            scope_id: self.scope_id.clone(),
            stream_id: self.stream_id.clone(),
            epoch: self.epoch,
            serialized_group_state: self.serialized_group_state.clone(),
            exporter_secret: OpenMlsExporterSecret {
                bytes: self.exporter_secret.bytes.clone(),
            },
        }
    }
}

impl PartialEq for OpenMlsPersistedEpoch {
    fn eq(&self, other: &Self) -> bool {
        self.scope_id == other.scope_id
            && self.stream_id == other.stream_id
            && self.epoch == other.epoch
            && *self.serialized_group_state == *other.serialized_group_state
            && self.exporter_secret == other.exporter_secret
    }
}

impl Eq for OpenMlsPersistedEpoch {}

impl std::fmt::Debug for OpenMlsPersistedEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsPersistedEpoch")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("serialized_group_state", &"redacted")
            .field("exporter_secret", &"redacted")
            .finish()
    }
}

pub struct OpenMlsCanonicalGroupState {
    pub scope_id: String,
    pub epoch: u64,
    pub serialized_group_state: Zeroizing<Vec<u8>>,
}

impl PartialEq for OpenMlsCanonicalGroupState {
    fn eq(&self, other: &Self) -> bool {
        self.scope_id == other.scope_id
            && self.epoch == other.epoch
            && *self.serialized_group_state == *other.serialized_group_state
    }
}

impl Eq for OpenMlsCanonicalGroupState {}

impl OpenMlsCanonicalGroupState {
    pub fn from_persisted_epoch(epoch: &OpenMlsPersistedEpoch) -> Self {
        Self {
            scope_id: epoch.scope_id.clone(),
            epoch: epoch.epoch,
            serialized_group_state: epoch.serialized_group_state.clone(),
        }
    }
}

impl std::fmt::Debug for OpenMlsCanonicalGroupState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsCanonicalGroupState")
            .field("scope_id", &self.scope_id)
            .field("epoch", &self.epoch)
            .field("serialized_group_state", &"redacted")
            .finish()
    }
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsLifecycleProof {
    pub initial_epoch: OpenMlsPersistedEpoch,
    pub added_epoch: OpenMlsPersistedEpoch,
    pub added_member_epoch: OpenMlsPersistedEpoch,
    pub added_epoch_advance: OpenMlsVerifiedEpochAdvance,
    pub added_epoch_commit_bytes: Vec<u8>,
    pub second_added_epoch: OpenMlsPersistedEpoch,
    pub existing_member_after_second_add_epoch: OpenMlsPersistedEpoch,
    pub rotated_epoch: OpenMlsPersistedEpoch,
    pub rotated_epoch_advance: OpenMlsVerifiedEpochAdvance,
    pub welcome_bytes: Vec<u8>,
    pub removed_participant_id: String,
    pub removal_commit_bytes: Vec<u8>,
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsAddMemberResult {
    pub welcome_bytes: Vec<u8>,
    pub commit_bytes: Vec<u8>,
    pub updated_epoch: OpenMlsPersistedEpoch,
    pub epoch_advance: OpenMlsVerifiedEpochAdvance,
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsRemoveMembersResult {
    pub commit_bytes: Vec<u8>,
    pub updated_epoch: OpenMlsPersistedEpoch,
    pub epoch_advance: OpenMlsVerifiedEpochAdvance,
    pub removed_member_count: usize,
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsSelfUpdateResult {
    pub commit_bytes: Vec<u8>,
    pub updated_epoch: OpenMlsPersistedEpoch,
    pub epoch_advance: OpenMlsVerifiedEpochAdvance,
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsJoinedWelcome {
    pub group: OpenMlsCanonicalGroupState,
    pub own_leaf_signing_public_key: Vec<u8>,
}

#[derive(PartialEq, Eq)]
pub enum OpenMlsProcessedCommit {
    Active {
        group: OpenMlsCanonicalGroupState,
        update_path_present: bool,
        closure: Option<OpenMlsAuthenticatedSpaceClosure>,
    },
    SelfRemoved {
        epoch: u64,
        closure: Option<OpenMlsAuthenticatedSpaceClosure>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenMlsSpaceClosureMarker {
    version: u8,
    kind: String,
    space_id: String,
    scope_id: String,
    closed_at_epoch: u64,
}

impl OpenMlsSpaceClosureMarker {
    pub fn new(
        space_id: &str,
        scope_id: &str,
        closed_at_epoch: u64,
    ) -> Result<Self, EnvelopeCryptoError> {
        crate::validate_sync_scope_id(space_id).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::EnvelopeShapeFailureSite::CryptoClosureSpaceIdValidate.rejection(error),
            )
        })?;
        crate::validate_sync_scope_id(scope_id).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::EnvelopeShapeFailureSite::CryptoClosureScopeIdValidate.rejection(error),
            )
        })?;
        if closed_at_epoch < 2 {
            return Err(EnvelopeCryptoError::InvalidEpoch);
        }
        Ok(Self {
            version: 1,
            kind: "space-closure".into(),
            space_id: space_id.into(),
            scope_id: scope_id.into(),
            closed_at_epoch,
        })
    }

    pub fn space_id(&self) -> &str {
        &self.space_id
    }
    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub fn closed_at_epoch(&self) -> u64 {
        self.closed_at_epoch
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, EnvelopeCryptoError> {
        serde_json::to_vec(self).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::JsonFailureSite::CryptoClosureMarkerJsonEncode.rejection(error.classify()),
            )
        })
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EnvelopeCryptoError> {
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
        }
        let marker: Self = serde_json::from_slice(bytes).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::JsonFailureSite::CryptoClosureMarkerJsonDecode.rejection(error.classify()),
            )
        })?;
        let expected = Self::new(&marker.space_id, &marker.scope_id, marker.closed_at_epoch)?;
        if marker != expected || marker.to_bytes()? != bytes {
            return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
        }
        Ok(marker)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMlsAuthenticatedSpaceClosure {
    pub marker: OpenMlsSpaceClosureMarker,
    pub committer_mls_signature_key: Vec<u8>,
    pub committer_credential_bytes: Vec<u8>,
    pub parent_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMlsRemovalProposal {
    pub sender_mls_signature_key: Vec<u8>,
    pub removed_mls_signature_key: Vec<u8>,
}

pub struct OpenMlsValidatedCommit {
    current_scope_id: String,
    current_epoch: u64,
    reloaded: crate::ReloadedOpenMlsGroupState,
    staged_commit: Box<StagedCommit>,
    removal_proposals: Vec<OpenMlsRemovalProposal>,
    closure: Option<OpenMlsAuthenticatedSpaceClosure>,
    update_path_present: bool,
}

impl OpenMlsValidatedCommit {
    pub fn update_path_present(&self) -> bool {
        self.update_path_present
    }

    pub fn closure(&self) -> Option<&OpenMlsAuthenticatedSpaceClosure> {
        self.closure.as_ref()
    }

    pub fn removal_proposals(&self) -> &[OpenMlsRemovalProposal] {
        &self.removal_proposals
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMlsRelayHeaderAuthenticatedData {
    pub scope_id: String,
    pub stream_id: String,
    pub epoch: u64,
    pub lane_sequence: u64,
    pub kind: String,
    pub protection_profile: String,
    pub author_participant_id: String,
    pub author_device_id: String,
    pub signed_epoch: u64,
    pub header_lane_sequence: u64,
    pub has_head_attestation_digest: bool,
    pub head_attestation_digest: String,
    pub has_commit_sha256: bool,
    pub commit_sha256: String,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
}

const RELAY_HEADER_AUTHENTICATED_DATA_DOMAIN: &[u8] = b"facets.relay-header-authenticated-data.v2";

fn relay_header_field_length_invalid(_: std::num::TryFromIntError) -> EnvelopeCryptoError {
    EnvelopeCryptoError::InvalidPublicData
}

fn relay_header_text_field_invalid(_: std::string::FromUtf8Error) -> EnvelopeCryptoError {
    EnvelopeCryptoError::InvalidPublicData
}

impl OpenMlsRelayHeaderAuthenticatedData {
    pub fn to_bytes(&self) -> Result<Vec<u8>, EnvelopeCryptoError> {
        let optional = |present: bool, value: &str| {
            if present {
                [&[1_u8][..], value.as_bytes()].concat()
            } else {
                vec![0]
            }
        };
        Ok([
            RELAY_HEADER_AUTHENTICATED_DATA_DOMAIN.to_vec(),
            self.scope_id.as_bytes().to_vec(),
            self.stream_id.as_bytes().to_vec(),
            self.epoch.to_be_bytes().to_vec(),
            self.lane_sequence.to_be_bytes().to_vec(),
            self.kind.as_bytes().to_vec(),
            self.protection_profile.as_bytes().to_vec(),
            self.author_participant_id.as_bytes().to_vec(),
            self.author_device_id.as_bytes().to_vec(),
            self.signed_epoch.to_be_bytes().to_vec(),
            self.header_lane_sequence.to_be_bytes().to_vec(),
            optional(
                self.has_head_attestation_digest,
                &self.head_attestation_digest,
            ),
            optional(self.has_commit_sha256, &self.commit_sha256),
            self.authority_frontier_id.as_bytes().to_vec(),
            self.frontier_epoch.to_be_bytes().to_vec(),
        ]
        .iter()
        .flat_map(|field| {
            (field.len() as u64)
                .to_be_bytes()
                .into_iter()
                .chain(field.iter().copied())
        })
        .collect())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EnvelopeCryptoError> {
        let mut fields = Vec::new();
        let mut cursor = 0_usize;
        while cursor < bytes.len() {
            let length = bytes
                .get(cursor..cursor + 8)
                .and_then(|prefix| prefix.as_array::<8>())
                .copied()
                .map(u64::from_be_bytes)
                .ok_or(EnvelopeCryptoError::InvalidPublicData)?;
            let length = usize::try_from(length).map_err(relay_header_field_length_invalid)?;
            cursor += 8;
            let end = cursor
                .checked_add(length)
                .filter(|end| *end <= bytes.len())
                .ok_or(EnvelopeCryptoError::InvalidPublicData)?;
            fields.push(&bytes[cursor..end]);
            cursor = end;
        }
        let [domain, scope_id, stream_id, epoch, lane_sequence, kind, protection_profile, author_participant_id, author_device_id, signed_epoch, header_lane_sequence, head_attestation_digest, commit_sha256, authority_frontier_id, frontier_epoch] =
            fields.as_slice()
        else {
            return Err(EnvelopeCryptoError::InvalidPublicData);
        };
        if *domain != RELAY_HEADER_AUTHENTICATED_DATA_DOMAIN {
            return Err(EnvelopeCryptoError::InvalidPublicData);
        }
        let text = |field: &[u8]| {
            String::from_utf8(field.to_vec()).map_err(relay_header_text_field_invalid)
        };
        let number = |field: &[u8]| {
            field
                .as_array::<8>()
                .copied()
                .map(u64::from_be_bytes)
                .ok_or(EnvelopeCryptoError::InvalidPublicData)
        };
        let optional = |field: &[u8]| match field.split_first() {
            Some((0, [])) => Ok((false, String::new())),
            Some((1, value)) => text(value).map(|value| (true, value)),
            _ => Err(EnvelopeCryptoError::InvalidPublicData),
        };
        let (has_head_attestation_digest, head_attestation_digest) =
            optional(head_attestation_digest)?;
        let (has_commit_sha256, commit_sha256) = optional(commit_sha256)?;
        let decoded = Self {
            scope_id: text(scope_id)?,
            stream_id: text(stream_id)?,
            epoch: number(epoch)?,
            lane_sequence: number(lane_sequence)?,
            kind: text(kind)?,
            protection_profile: text(protection_profile)?,
            author_participant_id: text(author_participant_id)?,
            author_device_id: text(author_device_id)?,
            signed_epoch: number(signed_epoch)?,
            header_lane_sequence: number(header_lane_sequence)?,
            has_head_attestation_digest,
            head_attestation_digest,
            has_commit_sha256,
            commit_sha256,
            authority_frontier_id: text(authority_frontier_id)?,
            frontier_epoch: number(frontier_epoch)?,
        };
        if decoded.to_bytes()? != bytes {
            return Err(EnvelopeCryptoError::InvalidPublicData);
        }
        Ok(decoded)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct OpenMlsOpenedApplicationMessage {
    pub authenticated_data: Option<OpenMlsRelayHeaderAuthenticatedData>,
    pub application_payload_bytes: Vec<u8>,
    pub sender_mls_signature_key: Vec<u8>,
    pub sender_credential_bytes: Vec<u8>,
    pub authenticated_epoch: u64,
}

impl std::fmt::Debug for OpenMlsOpenedApplicationMessage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsOpenedApplicationMessage")
            .field(
                "application_payload_bytes",
                &format_args!("<redacted:{} bytes>", self.application_payload_bytes.len()),
            )
            .field("sender_mls_signature_key", &self.sender_mls_signature_key)
            .field("sender_credential_bytes", &self.sender_credential_bytes)
            .field("authenticated_epoch", &self.authenticated_epoch)
            .finish()
    }
}

pub use super::openmls_diagnostic_codes::OpenMlsApplicationRejectionCode;

pub struct OpenMlsApplicationMessageRejection {
    rejection_code: OpenMlsApplicationRejectionCode,
    local_state_failure: bool,
}

impl OpenMlsApplicationMessageRejection {
    fn new(rejection_code: OpenMlsApplicationRejectionCode, local_state_failure: bool) -> Self {
        Self {
            rejection_code,
            local_state_failure,
        }
    }

    pub fn is_local_state_failure(&self) -> bool {
        self.local_state_failure
    }

    pub fn rejection_code(&self) -> OpenMlsApplicationRejectionCode {
        self.rejection_code.public_projection()
    }

    pub fn diagnostic_code(&self) -> OpenMlsApplicationRejectionCode {
        self.rejection_code
    }
}

impl std::fmt::Debug for OpenMlsApplicationMessageRejection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsApplicationMessageRejection")
            .field("rejection_code", &self.rejection_code)
            .field("local_state_failure", &self.local_state_failure)
            .field("detail", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMlsKeyPackageCredentialVerification {
    pub leaf_signing_public_key: Vec<u8>,
    pub credential_chain: crate::VerifiedFacetsMlsCredentialChain,
}

#[derive(PartialEq, Eq)]
pub struct OpenMlsKeyPackageMaterial {
    pub key_package_bytes: Vec<u8>,
    pub provider_state_bytes: Vec<u8>,
}

impl std::fmt::Debug for OpenMlsKeyPackageMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsKeyPackageMaterial")
            .field("key_package_bytes", &"redacted")
            .field("key_package_bytes_len", &self.key_package_bytes.len())
            .field("provider_state_bytes", &"redacted")
            .field("provider_state_bytes_len", &self.provider_state_bytes.len())
            .finish()
    }
}

impl Drop for OpenMlsKeyPackageMaterial {
    fn drop(&mut self) {
        self.key_package_bytes.zeroize();
        self.provider_state_bytes.zeroize();
    }
}

pub(crate) const FACETS_OPENMLS_CIPHERSUITE: Ciphersuite =
    Ciphersuite::MLS_128_MLKEM768X25519_AES128GCM_SHA256_Ed25519;

pub(crate) const OPENMLS_APPLICATION_MESSAGE_MAX_FRAMING_BYTES: usize = 2
    + 2
    + (2 + crate::MAX_SYNC_LOCATOR_ID_BYTES)
    + 8
    + 1
    + 1
    + (1 + 12 + 16)
    + 4
    + 4
    + (2 + 64)
    + 16
    + (FACETS_OPENMLS_PADDING_SIZE - 1);

pub fn create_openmls_initial_epoch_for_certified_device(
    scope_id: &str,
    stream_id: &str,
    participant_id: &str,
    leaf_signer: &OpenMlsDeviceSigningKeyPair,
    device_identity_certificate_bytes: Vec<u8>,
    mls_leaf_certificate_bytes: Vec<u8>,
) -> Result<OpenMlsPersistedEpoch, EnvelopeCryptoError> {
    if scope_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyScopeId);
    }
    if stream_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyStreamId);
    }
    if participant_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyParticipantId);
    }
    if leaf_signer.public_key().is_empty() || leaf_signer.private_key().is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    let credential_bytes = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
        device_identity_certificate_bytes,
        mls_leaf_certificate_bytes,
    })
    .map_err(|error| EnvelopeCryptoError::MlsInitialCredentialChainEncoding(Box::new(error)))?;
    let provider = FacetsOpenMlsProvider::new()?;
    let signer = SignatureKeyPair::from_raw(
        FACETS_OPENMLS_CIPHERSUITE.signature_algorithm(),
        leaf_signer.private_key().to_vec(),
        leaf_signer.public_key().to_vec(),
    );
    signer.store(provider.storage()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsMemoryStorageFailureSite::CryptoInitialSignerStore.rejection(error),
        )
    })?;
    let credential = CredentialWithKey {
        credential: Credential::new(facets_mls_credential_type(), credential_bytes),
        signature_key: signer.public().into(),
    };
    let mut group = MlsGroup::new_with_group_id(
        &provider,
        &signer,
        &facets_openmls_group_create_config(),
        openmls_group_id_for_scope(scope_id),
        credential,
    )
    .map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_initial_group_create(error),
        )
    })?;
    group
        .self_update(&provider, &signer, LeafNodeParameters::default())
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_initial_group_self_update(error),
            )
        })?;
    group.merge_pending_commit(&provider).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_initial_pending_commit_merge(error),
        )
    })?;
    if group.epoch().as_u64() == 0 {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }

    let exporter_secret = group
        .export_secret(
            provider.crypto(),
            "facets-envelope",
            stream_id.as_bytes(),
            32,
        )
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_initial_exporter_secret(error),
            )
        })?;
    persisted_epoch_from_group(scope_id, stream_id, &provider, &group, exporter_secret)
}

#[cfg(any(test, feature = "test-support"))]
pub fn run_openmls_lifecycle_proof(
    scope_id: &str,
    stream_id: &str,
    owner_participant_id: &str,
    added_participant_id: &str,
) -> Result<OpenMlsLifecycleProof, EnvelopeCryptoError> {
    let owner_signer = crate::generate_openmls_device_signing_key_pair()?;
    let added_signer = crate::generate_openmls_device_signing_key_pair()?;
    run_openmls_lifecycle_proof_with_device_signers(
        scope_id,
        stream_id,
        owner_participant_id,
        &owner_signer,
        added_participant_id,
        &added_signer,
    )
}

#[cfg(any(test, feature = "test-support"))]
pub fn run_openmls_lifecycle_proof_with_device_signers(
    scope_id: &str,
    stream_id: &str,
    owner_participant_id: &str,
    owner_device_signer: &OpenMlsDeviceSigningKeyPair,
    added_participant_id: &str,
    added_device_signer: &OpenMlsDeviceSigningKeyPair,
) -> Result<OpenMlsLifecycleProof, EnvelopeCryptoError> {
    if scope_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyScopeId);
    }
    if stream_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyStreamId);
    }
    if owner_participant_id.trim().is_empty() || added_participant_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyParticipantId);
    }
    if owner_participant_id == added_participant_id {
        return Err(EnvelopeCryptoError::ParticipantNotGranted);
    }

    let (owner_device_certificate, owner_leaf_certificate) =
        test_facets_mls_credential_certificates(owner_participant_id, owner_device_signer)?;
    let owner_added_epoch = create_openmls_initial_epoch_for_certified_device(
        scope_id,
        stream_id,
        owner_participant_id,
        owner_device_signer,
        owner_device_certificate,
        owner_leaf_certificate,
    )?;
    let (added_device_certificate, added_leaf_certificate) =
        test_facets_mls_credential_certificates(added_participant_id, added_device_signer)?;
    let added_key_package = generate_openmls_key_package_material_for_certified_device(
        added_participant_id,
        added_device_signer,
        added_device_certificate,
        added_leaf_certificate,
        KeyPackageReuse::SingleUse,
    )?;
    let addition =
        add_member_to_openmls_group(&owner_added_epoch, &added_key_package.key_package_bytes)?;
    let added_join = join_openmls_group_from_welcome(
        scope_id,
        &addition.welcome_bytes,
        &added_key_package.provider_state_bytes,
        addition.updated_epoch.epoch,
        added_device_signer.public_key(),
    )?;
    let added_group = crate::load_openmls_group_from_canonical_state(&added_join.group)?;
    let added_participant_secret = added_group.exporter_secret_for_stream(stream_id)?;
    let added_member_persisted = persisted_epoch_from_group(
        scope_id,
        stream_id,
        added_group.provider(),
        added_group.group(),
        added_participant_secret.clone(),
    )?;

    let second_added_signer = crate::generate_openmls_device_signing_key_pair()?;
    let (second_added_device_certificate, second_added_leaf_certificate) =
        test_facets_mls_credential_certificates(
            &format!("{added_participant_id}-second"),
            &second_added_signer,
        )?;
    let second_added_key_package = generate_openmls_key_package_material_for_certified_device(
        &format!("{added_participant_id}-second"),
        &second_added_signer,
        second_added_device_certificate,
        second_added_leaf_certificate,
        KeyPackageReuse::SingleUse,
    )?;
    let second_addition = add_member_to_openmls_group(
        &addition.updated_epoch,
        &second_added_key_package.key_package_bytes,
    )?;
    let OpenMlsProcessedCommit::Active {
        group: existing_member_after_second_add,
        ..
    } = process_openmls_commit(
        &OpenMlsCanonicalGroupState::from_persisted_epoch(&added_member_persisted),
        &second_addition.commit_bytes,
    )?
    else {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    };
    let existing_member_group =
        crate::load_openmls_group_from_canonical_state(&existing_member_after_second_add)?;
    let existing_member_after_second_add_secret =
        existing_member_group.exporter_secret_for_stream(stream_id)?;
    let existing_member_after_second_add_epoch = persisted_epoch_from_group(
        scope_id,
        stream_id,
        existing_member_group.provider(),
        existing_member_group.group(),
        existing_member_after_second_add_secret,
    )?;

    let removal = remove_members_from_openmls_group(
        &addition.updated_epoch,
        &[added_device_signer.public_key().to_vec()],
    )?;
    if removal.removed_member_count != 1
        || removal.updated_epoch.exporter_secret.expose_bytes()
            == added_participant_secret.as_slice()
    {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let removal_commit_bytes = removal.commit_bytes;
    let rotated_persisted = removal.updated_epoch;
    let rotated_epoch_advance = removal.epoch_advance;

    Ok(OpenMlsLifecycleProof {
        initial_epoch: owner_added_epoch,
        added_epoch: addition.updated_epoch,
        added_member_epoch: added_member_persisted,
        added_epoch_advance: addition.epoch_advance,
        added_epoch_commit_bytes: addition.commit_bytes,
        second_added_epoch: second_addition.updated_epoch,
        existing_member_after_second_add_epoch,
        rotated_epoch: rotated_persisted,
        rotated_epoch_advance,
        welcome_bytes: addition.welcome_bytes,
        removed_participant_id: added_participant_id.to_string(),
        removal_commit_bytes,
    })
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_facets_local_root_for_account(
    account_subject: &str,
) -> Result<crate::LocalRootSecret, EnvelopeCryptoError> {
    use std::hash::{Hash, Hasher};
    let mut bytes = vec![0_u8; 32];
    for (lane, chunk) in bytes.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (lane, account_subject).hash(&mut hasher);
        chunk.copy_from_slice(&hasher.finish().to_be_bytes());
    }
    crate::LocalRootSecret::from_bytes(bytes).map_err(EnvelopeCryptoError::MlsFixtureLocalRoot)
}

#[cfg(any(test, feature = "test-support"))]
fn test_facets_account_root(
    participant_id: &str,
) -> Result<crate::LocalRootSecret, EnvelopeCryptoError> {
    test_facets_local_root_for_account(&test_facets_credential_identity(participant_id).0)
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_facets_account_binding_public_key(
    participant_id: &str,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    Ok(crate::account_binding_public_key_bytes(
        &test_facets_account_root(participant_id)?,
    ))
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_facets_credential_identity(participant_id: &str) -> (String, String, String) {
    match participant_id.strip_prefix("participant-") {
        Some(suffix) => (
            format!("account-{suffix}"),
            format!("device-{suffix}"),
            format!("device-{suffix}"),
        ),
        None => (
            format!("test-account-{participant_id}"),
            format!("test-device-{participant_id}"),
            format!("test-binding-{participant_id}"),
        ),
    }
}

#[cfg(any(test, feature = "test-support"))]
fn test_facets_mls_credential_certificates(
    participant_id: &str,
    leaf_signer: &OpenMlsDeviceSigningKeyPair,
) -> Result<(Vec<u8>, Vec<u8>), EnvelopeCryptoError> {
    let local_root = test_facets_account_root(participant_id)?;
    let (account_id, device_id, device_binding_id) =
        test_facets_credential_identity(participant_id);
    let device_identity_signer = crate::generate_openmls_device_signing_key_pair()?;
    let device_identity_public_key = device_identity_signer.public_key().to_vec();
    let device_certificate = crate::issue_device_identity_certificate(
        &local_root,
        crate::DeviceIdentityCertificateIssueRequest {
            account_id,
            device_id,
            device_binding_id,
            device_identity_public_key: device_identity_public_key.clone(),
            authority_generation: 1,
            algorithm_suite: crate::FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            reserved_attestation: Vec::new(),
        },
    )
    .map_err(|error| EnvelopeCryptoError::MlsFixtureDeviceCertificateIssue(Box::new(error)))?;
    let leaf_certificate = crate::issue_mls_leaf_certificate(
        &device_identity_signer,
        crate::MlsLeafCertificateIssueRequest {
            device_identity_public_key,
            mls_leaf_signing_public_key: leaf_signer.public_key().to_vec(),
            participant_id: participant_id.to_string(),
            authority_generation: 1,
            algorithm_suite: crate::FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
        },
    )
    .map_err(|error| EnvelopeCryptoError::MlsFixtureLeafCertificateIssue(Box::new(error)))?;
    Ok((device_certificate, leaf_certificate))
}

#[cfg(feature = "test-support")]
pub struct OpenMlsCertifiedKeyPackageTestRequest<'a> {
    pub local_root: &'a crate::LocalRootSecret,
    pub account_subject: &'a str,
    pub participant_id: &'a str,
    pub device_id: &'a str,
    pub device_identity_signer: &'a OpenMlsDeviceSigningKeyPair,
    pub leaf_signer: &'a OpenMlsDeviceSigningKeyPair,
    pub authority_generation: u64,
}

#[cfg(feature = "test-support")]
pub fn generate_openmls_certified_key_package_material_for_test_identity(
    request: OpenMlsCertifiedKeyPackageTestRequest<'_>,
) -> Result<OpenMlsKeyPackageMaterial, EnvelopeCryptoError> {
    let device_identity_public_key = request.device_identity_signer.public_key().to_vec();
    let device_certificate = crate::issue_device_identity_certificate(
        request.local_root,
        crate::DeviceIdentityCertificateIssueRequest {
            account_id: request.account_subject.to_string(),
            device_id: request.device_id.to_string(),
            device_binding_id: request.device_id.to_string(),
            device_identity_public_key: device_identity_public_key.clone(),
            authority_generation: request.authority_generation,
            algorithm_suite: crate::FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
            reserved_attestation: Vec::new(),
        },
    )
    .map_err(|error| EnvelopeCryptoError::MlsTestIdentityDeviceCertificateIssue(Box::new(error)))?;
    let leaf_certificate = crate::issue_mls_leaf_certificate(
        request.device_identity_signer,
        crate::MlsLeafCertificateIssueRequest {
            device_identity_public_key,
            mls_leaf_signing_public_key: request.leaf_signer.public_key().to_vec(),
            participant_id: request.participant_id.to_string(),
            authority_generation: request.authority_generation,
            algorithm_suite: crate::FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
        },
    )
    .map_err(|error| EnvelopeCryptoError::MlsTestIdentityLeafCertificateIssue(Box::new(error)))?;
    generate_openmls_key_package_material_for_certified_device(
        request.participant_id,
        request.leaf_signer,
        device_certificate,
        leaf_certificate,
        KeyPackageReuse::SingleUse,
    )
}

#[cfg(feature = "test-support")]
pub fn generate_openmls_certified_key_package_material_for_test(
    participant_id: &str,
    leaf_signer: &OpenMlsDeviceSigningKeyPair,
) -> Result<OpenMlsKeyPackageMaterial, EnvelopeCryptoError> {
    let (device_certificate, leaf_certificate) =
        test_facets_mls_credential_certificates(participant_id, leaf_signer)?;
    generate_openmls_key_package_material_for_certified_device(
        participant_id,
        leaf_signer,
        device_certificate,
        leaf_certificate,
        KeyPackageReuse::SingleUse,
    )
}
pub fn create_openmls_application_message_with_persisted_state(
    current_epoch: &OpenMlsPersistedEpoch,
    authenticated_data: Option<&OpenMlsRelayHeaderAuthenticatedData>,
    application_payload_bytes: &[u8],
) -> Result<(Vec<u8>, OpenMlsPersistedEpoch), EnvelopeCryptoError> {
    create_openmls_application_message_with_persisted_state_inner(
        current_epoch,
        None,
        authenticated_data,
        application_payload_bytes,
    )
}

pub fn create_openmls_application_message_with_persisted_state_for_bound_leaf(
    current_epoch: &OpenMlsPersistedEpoch,
    expected_own_leaf_signing_public_key: &[u8],
    authenticated_data: Option<&OpenMlsRelayHeaderAuthenticatedData>,
    application_payload_bytes: &[u8],
) -> Result<(Vec<u8>, OpenMlsPersistedEpoch), EnvelopeCryptoError> {
    if expected_own_leaf_signing_public_key.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsOwnLeafSigningKeyMismatch);
    }
    create_openmls_application_message_with_persisted_state_inner(
        current_epoch,
        Some(expected_own_leaf_signing_public_key),
        authenticated_data,
        application_payload_bytes,
    )
}

fn create_openmls_application_message_with_persisted_state_inner(
    current_epoch: &OpenMlsPersistedEpoch,
    expected_own_leaf_signing_public_key: Option<&[u8]>,
    authenticated_data: Option<&OpenMlsRelayHeaderAuthenticatedData>,
    application_payload_bytes: &[u8],
) -> Result<(Vec<u8>, OpenMlsPersistedEpoch), EnvelopeCryptoError> {
    if application_payload_bytes.is_empty() {
        return Err(EnvelopeCryptoError::InvalidPublicData);
    }

    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let expected_own_leaf_index = reloaded.group().own_leaf_index();
    let signature_key = reloaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?
        .signature_key()
        .as_slice()
        .to_vec();
    if expected_own_leaf_signing_public_key
        .is_some_and(|expected| expected != signature_key.as_slice())
    {
        return Err(EnvelopeCryptoError::OpenMlsOwnLeafSigningKeyMismatch);
    }
    let signer = SignatureKeyPair::read(
        reloaded.provider().storage(),
        &signature_key,
        reloaded.group().ciphersuite().signature_algorithm(),
    )
    .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
    let marker_bytes = authenticated_data
        .map(OpenMlsRelayHeaderAuthenticatedData::to_bytes)
        .transpose()?
        .unwrap_or_default();
    let message = reloaded.with_group_mut(|provider, group| {
        group.set_aad(marker_bytes);
        group
            .create_message(provider, &signer, application_payload_bytes)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_application_message_create(
                        error,
                    ),
                )
            })
    })?;
    let message_bytes = message.to_bytes().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_application_message_encode(error),
        )
    })?;
    if reloaded.group().own_leaf_index() != expected_own_leaf_index {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let exporter_secret = reloaded.exporter_secret_for_stream(&current_epoch.stream_id)?;
    let persisted_epoch = persisted_epoch_from_group(
        &current_epoch.scope_id,
        &current_epoch.stream_id,
        reloaded.provider(),
        reloaded.group(),
        exporter_secret,
    )?;
    Ok((message_bytes, persisted_epoch))
}

#[cfg(feature = "test-support")]
pub fn create_openmls_application_message_with_persisted_state_for_test(
    current_epoch: &OpenMlsPersistedEpoch,
    application_payload_bytes: &[u8],
) -> Result<(Vec<u8>, OpenMlsPersistedEpoch), EnvelopeCryptoError> {
    create_openmls_application_message_with_persisted_state(
        current_epoch,
        None,
        application_payload_bytes,
    )
}

pub fn process_openmls_application_message_with_persisted_state(
    current_epoch: &OpenMlsPersistedEpoch,
    message_bytes: &[u8],
) -> Result<
    (OpenMlsOpenedApplicationMessage, OpenMlsPersistedEpoch),
    OpenMlsApplicationMessageRejection,
> {
    if message_bytes.is_empty() {
        return Err(openmls_application_message_rejection(
            OpenMlsApplicationRejectionCode::EmptyMessage,
        ));
    }
    let mut reloaded =
        crate::load_openmls_group_from_persisted_epoch(current_epoch).map_err(|error| {
            openmls_application_state_failure(group_state_rejection_code(
                &error,
                OpenMlsApplicationRejectionCode::GroupStateLoad,
            ))
        })?;
    let expected_own_leaf_index = reloaded.group().own_leaf_index();
    let message = MlsMessageIn::tls_deserialize_exact(message_bytes).map_err(|error| {
        openmls_application_message_rejection(message_decoding_rejection_code(&error))
    })?;
    let protocol_message = message.try_into_protocol_message().map_err(|error| {
        openmls_application_message_rejection(protocol_message_rejection_code(&error))
    })?;
    let processed = reloaded.with_group_mut(|provider, group| {
        group
            .process_message(provider, protocol_message)
            .map_err(|error| {
                let rejection_code = openmls_process_message_error_code(&error);
                if matches!(
                    error,
                    ProcessMessageError::GroupStateError(_)
                        | ProcessMessageError::StorageError(_)
                        | ProcessMessageError::LibraryError(_)
                ) {
                    openmls_application_state_failure(rejection_code)
                } else {
                    openmls_application_message_rejection(rejection_code)
                }
            })
    })?;
    if matches!(
        processed.content(),
        ProcessedMessageContent::OwnPrivateMessage
    ) {
        return Err(openmls_application_message_rejection(
            OpenMlsApplicationRejectionCode::DecryptOwnMessage,
        ));
    }
    let sender_leaf_index = match processed.sender() {
        Sender::Member(index) => *index,
        _ => {
            return Err(openmls_application_message_rejection(
                OpenMlsApplicationRejectionCode::SenderNotMember,
            ));
        }
    };
    if processed.credential().credential_type() != facets_mls_credential_type() {
        return Err(openmls_application_message_rejection(
            OpenMlsApplicationRejectionCode::CredentialTypeInvalid,
        ));
    }
    let sender_credential_bytes = processed.credential().serialized_content().to_vec();
    let credential_leaf_signing_public_key =
        unverified_identity_from_facets_mls_credential_chain(&sender_credential_bytes)
            .map_err(|error| {
                openmls_application_message_rejection(credential_rejection_code(&error))
            })?
            .mls_leaf_signing_public_key;
    let authenticated_epoch = processed.epoch().as_u64();
    let sender_mls_signature_key = if authenticated_epoch == reloaded.group().epoch().as_u64() {
        let authenticated_sender =
            reloaded
                .group()
                .member_at(sender_leaf_index)
                .ok_or_else(|| {
                    openmls_application_message_rejection(
                        OpenMlsApplicationRejectionCode::AuthenticatedSenderMissing,
                    )
                })?;
        if authenticated_sender.signature_key != credential_leaf_signing_public_key {
            return Err(openmls_application_message_rejection(
                OpenMlsApplicationRejectionCode::CredentialLeafKeyMismatch,
            ));
        }
        authenticated_sender.signature_key
    } else {
        credential_leaf_signing_public_key
    };
    let header_aad = processed.aad().to_vec();
    let authenticated_data = if header_aad.is_empty() {
        None
    } else {
        Some(
            OpenMlsRelayHeaderAuthenticatedData::from_bytes(&header_aad).map_err(|error| {
                openmls_application_message_rejection(relay_header_aad_rejection_code(&error))
            })?,
        )
    };
    let application_payload_bytes = match processed.into_content() {
        ProcessedMessageContent::ApplicationMessage(message) => message.into_bytes(),
        _ => {
            return Err(openmls_application_message_rejection(
                OpenMlsApplicationRejectionCode::ContentNotApplication,
            ));
        }
    };
    if application_payload_bytes.is_empty() {
        return Err(openmls_application_message_rejection(
            OpenMlsApplicationRejectionCode::EmptyApplication,
        ));
    }
    if reloaded.group().own_leaf_index() != expected_own_leaf_index {
        return Err(openmls_application_message_rejection(
            OpenMlsApplicationRejectionCode::OwnLeafChanged,
        ));
    }
    let exporter_secret = reloaded
        .exporter_secret_for_stream(&current_epoch.stream_id)
        .map_err(|error| {
            openmls_application_state_failure(group_state_rejection_code(
                &error,
                OpenMlsApplicationRejectionCode::ExporterSecret,
            ))
        })?;
    let persisted_epoch = persisted_epoch_from_group(
        &current_epoch.scope_id,
        &current_epoch.stream_id,
        reloaded.provider(),
        reloaded.group(),
        exporter_secret,
    )
    .map_err(|error| {
        openmls_application_state_failure(group_state_rejection_code(
            &error,
            OpenMlsApplicationRejectionCode::GroupStatePersist,
        ))
    })?;
    Ok((
        OpenMlsOpenedApplicationMessage {
            authenticated_data,
            application_payload_bytes,
            sender_mls_signature_key,
            sender_credential_bytes,
            authenticated_epoch,
        },
        persisted_epoch,
    ))
}

fn openmls_application_message_rejection(
    rejection_code: OpenMlsApplicationRejectionCode,
) -> OpenMlsApplicationMessageRejection {
    OpenMlsApplicationMessageRejection::new(rejection_code, false)
}

fn openmls_application_state_failure(
    rejection_code: OpenMlsApplicationRejectionCode,
) -> OpenMlsApplicationMessageRejection {
    OpenMlsApplicationMessageRejection::new(rejection_code, true)
}

fn group_state_rejection_code(
    error: &EnvelopeCryptoError,
    state_failure: OpenMlsApplicationRejectionCode,
) -> OpenMlsApplicationRejectionCode {
    if let Some(code) = error.mls_diagnostic_code() {
        return code;
    }
    match error {
        EnvelopeCryptoError::EmptyScopeId
        | EnvelopeCryptoError::EmptyStreamId
        | EnvelopeCryptoError::ScopeIdTooLong
        | EnvelopeCryptoError::StreamIdTooLong
        | EnvelopeCryptoError::InvalidScopeId
        | EnvelopeCryptoError::InvalidStreamId
        | EnvelopeCryptoError::InvalidEpoch => {
            OpenMlsApplicationRejectionCode::GroupStateCoordinates
        }
        _ => state_failure,
    }
}

fn relay_header_aad_rejection_code(_: &EnvelopeCryptoError) -> OpenMlsApplicationRejectionCode {
    OpenMlsApplicationRejectionCode::MessageDecoding
}

fn message_decoding_rejection_code(error: &tls_codec::Error) -> OpenMlsApplicationRejectionCode {
    match error {
        tls_codec::Error::EndOfStream => OpenMlsApplicationRejectionCode::MessageTruncated,
        tls_codec::Error::TrailingData => OpenMlsApplicationRejectionCode::MessageTrailingData,
        _ => OpenMlsApplicationRejectionCode::MessageDecoding,
    }
}

fn protocol_message_rejection_code(
    error: &openmls::framing::errors::ProtocolMessageError,
) -> OpenMlsApplicationRejectionCode {
    match error {
        openmls::framing::errors::ProtocolMessageError::WrongWireFormat => {
            OpenMlsApplicationRejectionCode::ProtocolMessageConversion
        }
    }
}

fn credential_rejection_code(error: &FacetsMlsCertificateError) -> OpenMlsApplicationRejectionCode {
    match error {
FacetsMlsCertificateError::UnsupportedVersion | FacetsMlsCertificateError::VersionMismatch | FacetsMlsCertificateError::UnsupportedAlgorithmSuite => OpenMlsApplicationRejectionCode::AuthenticatedCredentialUnsupported,
FacetsMlsCertificateError::TlsCodec(site, cause) => OpenMlsApplicationRejectionCode::TlsCodec(*site, *cause),
FacetsMlsCertificateError::Utf8Invalid => OpenMlsApplicationRejectionCode::CredentialCertificateUtf8Invalid,
FacetsMlsCertificateError::Utf8Incomplete => OpenMlsApplicationRejectionCode::CredentialCertificateUtf8Incomplete,
FacetsMlsCertificateError::MalformedEncoding => OpenMlsApplicationRejectionCode::CredentialCertificateMalformedEncoding,
FacetsMlsCertificateError::AuthorityGenerationRejected => OpenMlsApplicationRejectionCode::CredentialCertificateAuthorityGenerationRejected,
FacetsMlsCertificateError::FieldInconsistency => OpenMlsApplicationRejectionCode::CredentialCertificateFieldInconsistency,
FacetsMlsCertificateError::EmptyField => OpenMlsApplicationRejectionCode::CredentialCertificateEmptyField,
FacetsMlsCertificateError::LeafSigning(error) | FacetsMlsCertificateError::LeafVerification(error) => error.mls_diagnostic_code().unwrap_or(OpenMlsApplicationRejectionCode::AuthenticatedCredentialInvalid),
FacetsMlsCertificateError::DeviceSignatureVerification(error) => match error {
crate::RecoveryProofArtifactVerificationError::InvalidEncoding => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationInvalidEncoding,
crate::RecoveryProofArtifactVerificationError::InvalidSignature => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationInvalidSignature,
crate::RecoveryProofArtifactVerificationError::PublicKeyLengthInvalid => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationPublicKeyLengthInvalid,
crate::RecoveryProofArtifactVerificationError::PublicKeyPointInvalid => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationPublicKeyPointInvalid,
crate::RecoveryProofArtifactVerificationError::SignatureLengthInvalid => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationSignatureLengthInvalid,
crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed => OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationSignatureVerificationFailed,
},
}
}

fn openmls_process_message_error_code<StorageError>(
    error: &ProcessMessageError<StorageError>,
) -> OpenMlsApplicationRejectionCode {
    match error {
        ProcessMessageError::ValidationError(ValidationError::WrongGroupId) => {
            OpenMlsApplicationRejectionCode::ValidationWrongGroup
        }
        ProcessMessageError::ValidationError(ValidationError::WrongEpoch) => {
            OpenMlsApplicationRejectionCode::ValidationWrongEpoch
        }
        ProcessMessageError::ValidationError(ValidationError::UnknownMember) => {
            OpenMlsApplicationRejectionCode::ValidationUnknownMember
        }
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::GenerationOutOfBound,
        )) => OpenMlsApplicationRejectionCode::DecryptGenerationUnavailable,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::SecretTreeError(
                openmls::framing::errors::SecretTreeError::TooDistantInThePast,
            ),
        )) => OpenMlsApplicationRejectionCode::DecryptGenerationTooDistantPast,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::SecretTreeError(
                openmls::framing::errors::SecretTreeError::TooDistantInTheFuture,
            ),
        )) => OpenMlsApplicationRejectionCode::DecryptGenerationTooDistantFuture,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::AeadError,
        )) => OpenMlsApplicationRejectionCode::DecryptAuthentication,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::WrongWireFormat,
        )) => OpenMlsApplicationRejectionCode::DecryptWireFormat,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
            MessageDecryptionError::MalformedContent,
        )) => OpenMlsApplicationRejectionCode::DecryptMalformedContent,
        ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(_)) => {
            OpenMlsApplicationRejectionCode::DecryptSecretTree
        }
        ProcessMessageError::ValidationError(ValidationError::InvalidSignature) => {
            OpenMlsApplicationRejectionCode::ValidationSignature
        }
        ProcessMessageError::ValidationError(ValidationError::NoPastEpochData) => {
            OpenMlsApplicationRejectionCode::DecryptPastEpochUnavailable
        }
        ProcessMessageError::ValidationError(ValidationError::WrongWireFormat) => {
            OpenMlsApplicationRejectionCode::ValidationWireFormat
        }
        ProcessMessageError::ValidationError(ValidationError::UnencryptedApplicationMessage) => {
            OpenMlsApplicationRejectionCode::ValidationUnencryptedApplication
        }
        ProcessMessageError::ValidationError(ValidationError::NonMemberApplicationMessage) => {
            OpenMlsApplicationRejectionCode::ValidationNonMemberApplication
        }
        ProcessMessageError::ValidationError(_) => OpenMlsApplicationRejectionCode::ValidationOther,
        ProcessMessageError::IncompatibleWireFormat => {
            OpenMlsApplicationRejectionCode::WireFormatPolicy
        }
        ProcessMessageError::GroupStateError(_) => OpenMlsApplicationRejectionCode::GroupState,
        ProcessMessageError::StorageError(_) => OpenMlsApplicationRejectionCode::ProviderStorage,
        ProcessMessageError::LibraryError(_) => OpenMlsApplicationRejectionCode::OpenmlsLibrary,
        ProcessMessageError::InvalidCommit(_) => OpenMlsApplicationRejectionCode::InvalidCommit,
        ProcessMessageError::UnauthorizedExternalApplicationMessage => {
            OpenMlsApplicationRejectionCode::UnauthorizedExternalApplication
        }
        ProcessMessageError::UnauthorizedExternalCommitMessage => {
            OpenMlsApplicationRejectionCode::UnauthorizedExternalCommit
        }
        ProcessMessageError::UnsupportedProposalType => {
            OpenMlsApplicationRejectionCode::UnsupportedProposal
        }
    }
}

#[cfg(test)]
mod openmls_process_message_rejection_code_tests {
    use super::*;

    #[test]
    fn canonical_classifier_keeps_distinct_safe_decryption_and_epoch_codes() {
        let cases: [(ProcessMessageError<()>, &str); 5] = [
            (
                ProcessMessageError::ValidationError(ValidationError::WrongEpoch),
                "validation-wrong-epoch",
            ),
            (
                ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
                    MessageDecryptionError::GenerationOutOfBound,
                )),
                "decrypt-generation-unavailable",
            ),
            (
                ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
                    MessageDecryptionError::SecretTreeError(
                        openmls::framing::errors::SecretTreeError::TooDistantInTheFuture,
                    ),
                )),
                "decrypt-generation-too-distant-future",
            ),
            (
                ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
                    MessageDecryptionError::SecretTreeError(
                        openmls::framing::errors::SecretTreeError::TooDistantInThePast,
                    ),
                )),
                "decrypt-generation-too-distant-past",
            ),
            (
                ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
                    MessageDecryptionError::AeadError,
                )),
                "decrypt-authentication",
            ),
        ];

        for (error, expected_code) in cases {
            assert_eq!(
                openmls_process_message_error_code(&error).as_str(),
                expected_code
            );
        }
    }
}

pub fn add_member_to_openmls_group(
    current_epoch: &OpenMlsPersistedEpoch,
    key_package_bytes: &[u8],
) -> Result<OpenMlsAddMemberResult, EnvelopeCryptoError> {
    add_members_to_openmls_group(current_epoch, &[key_package_bytes])
}

pub fn add_members_to_openmls_group(
    current_epoch: &OpenMlsPersistedEpoch,
    key_packages: &[&[u8]],
) -> Result<OpenMlsAddMemberResult, EnvelopeCryptoError> {
    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let signature_key = reloaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?
        .signature_key()
        .as_slice()
        .to_vec();
    let signer = SignatureKeyPair::read(
        reloaded.provider().storage(),
        &signature_key,
        reloaded.group().ciphersuite().signature_algorithm(),
    )
    .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
    let key_packages = key_packages
        .iter()
        .map(|bytes| deserialize_openmls_key_package(bytes, reloaded.provider()))
        .collect::<Result<Vec<_>, _>>()?;

    let (commit, welcome_out, _group_info) = reloaded.with_group_mut(|provider, group| {
        group
            .add_members(provider, &signer, &key_packages)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_add_member_commit_create(error),
                )
            })
    })?;
    let welcome_bytes = welcome_out.tls_serialize_detached().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoAddMemberWelcomeEncode.rejection(error),
        )
    })?;
    let commit_bytes = commit.tls_serialize_detached().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoAddMemberCommitEncode.rejection(error),
        )
    })?;
    reloaded.with_group_mut(|provider, group| {
        group.merge_pending_commit(provider).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_add_member_pending_commit_merge(
                    error,
                ),
            )
        })
    })?;
    let exporter_secret = reloaded.exporter_secret_for_stream(&current_epoch.stream_id)?;
    let updated_epoch = persisted_epoch_from_group(
        &current_epoch.scope_id,
        &current_epoch.stream_id,
        reloaded.provider(),
        reloaded.group(),
        exporter_secret,
    )?;
    let epoch_advance = verified_openmls_epoch_advance(
        current_epoch.copy_for_epoch_transition(),
        updated_epoch.copy_for_epoch_transition(),
    )?;

    Ok(OpenMlsAddMemberResult {
        welcome_bytes,
        commit_bytes,
        updated_epoch,
        epoch_advance,
    })
}

pub fn join_openmls_group_from_welcome(
    scope_id: &str,
    welcome_bytes: &[u8],
    joiner_provider_state_bytes: &[u8],
    expected_epoch: u64,
    expected_leaf_signing_public_key: &[u8],
) -> Result<OpenMlsJoinedWelcome, EnvelopeCryptoError> {
    if scope_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyScopeId);
    }
    if welcome_bytes.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    if expected_epoch == 0 {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    if expected_leaf_signing_public_key.is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    let provider = load_openmls_provider_from_serialized_storage(joiner_provider_state_bytes)?;
    let message = MlsMessageIn::tls_deserialize_exact(welcome_bytes).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoWelcomeMessageDecode.rejection(error),
        )
    })?;
    let welcome = match message.extract() {
        MlsMessageBodyIn::Welcome(welcome) => welcome,
        _ => return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed),
    };
    let staged = StagedWelcome::new_from_welcome(
        &provider,
        &facets_openmls_group_join_config(),
        welcome,
        None,
    )
    .map_err(|error| match error {
        WelcomeError::NoMatchingKeyPackage => EnvelopeCryptoError::WelcomeNotAddressed,
        _ => EnvelopeCryptoError::OpenMlsLifecycleFailed,
    })?;
    if staged.group_context().group_id() != &openmls_group_id_for_scope(scope_id) {
        return Err(EnvelopeCryptoError::WelcomeScopeMismatch);
    }
    let group = staged.into_group(&provider).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_welcome_group_create(error),
        )
    })?;
    if group.epoch().as_u64() != expected_epoch {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    let own_leaf = group
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
    let own_leaf_signing_public_key = own_leaf.signature_key().as_slice().to_vec();
    if own_leaf_signing_public_key != expected_leaf_signing_public_key {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }

    Ok(OpenMlsJoinedWelcome {
        group: OpenMlsCanonicalGroupState {
            scope_id: scope_id.to_string(),
            epoch: group.epoch().as_u64(),
            serialized_group_state: persist_openmls_group_state(scope_id, &provider)?,
        },
        own_leaf_signing_public_key,
    })
}

pub fn openmls_welcome_references_key_package(
    welcome_bytes: &[u8],
    key_package_bytes: &[u8],
) -> Result<bool, EnvelopeCryptoError> {
    if welcome_bytes.is_empty() || key_package_bytes.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let provider = FacetsOpenMlsProvider::new()?;
    let key_package = deserialize_openmls_key_package(key_package_bytes, &provider)?;
    let key_package_ref = key_package.hash_ref(provider.crypto()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_welcome_key_package_hash(error),
        )
    })?;
    let message = MlsMessageIn::tls_deserialize_exact(welcome_bytes).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoWelcomeReferenceMessageDecode.rejection(error),
        )
    })?;
    let welcome = match message.extract() {
        MlsMessageBodyIn::Welcome(welcome) => welcome,
        _ => return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed),
    };
    Ok(welcome
        .secrets()
        .iter()
        .any(|secret| secret.new_member() == key_package_ref))
}

#[cfg(test)]
mod welcome_key_package_reference_tests {
    use super::*;

    #[test]
    fn welcome_reference_matches_only_the_key_package_admitted_by_the_commit() {
        let owner_signer = crate::generate_openmls_device_signing_key_pair()
            .expect("owner signer should generate");
        let admitted_signer = crate::generate_openmls_device_signing_key_pair()
            .expect("admitted signer should generate");
        let unrelated_signer = crate::generate_openmls_device_signing_key_pair()
            .expect("unrelated signer should generate");
        let (owner_device_certificate, owner_leaf_certificate) =
            test_facets_mls_credential_certificates("owner", &owner_signer)
                .expect("owner certificates should generate");
        let initial_epoch = create_openmls_initial_epoch_for_certified_device(
            "space-a",
            "space-authority",
            "owner",
            &owner_signer,
            owner_device_certificate,
            owner_leaf_certificate,
        )
        .expect("initial group should generate");
        let (admitted_device_certificate, admitted_leaf_certificate) =
            test_facets_mls_credential_certificates("admitted", &admitted_signer)
                .expect("admitted certificates should generate");
        let admitted = generate_openmls_key_package_material_for_certified_device(
            "admitted",
            &admitted_signer,
            admitted_device_certificate,
            admitted_leaf_certificate,
            KeyPackageReuse::SingleUse,
        )
        .expect("admitted KeyPackage should generate");
        let (unrelated_device_certificate, unrelated_leaf_certificate) =
            test_facets_mls_credential_certificates("unrelated", &unrelated_signer)
                .expect("unrelated certificates should generate");
        let unrelated = generate_openmls_key_package_material_for_certified_device(
            "unrelated",
            &unrelated_signer,
            unrelated_device_certificate,
            unrelated_leaf_certificate,
            KeyPackageReuse::SingleUse,
        )
        .expect("unrelated KeyPackage should generate");
        let addition = add_member_to_openmls_group(&initial_epoch, &admitted.key_package_bytes)
            .expect("member addition should generate a Welcome");

        assert_eq!(
            openmls_welcome_references_key_package(
                &addition.welcome_bytes,
                &admitted.key_package_bytes,
            ),
            Ok(true)
        );
        assert_eq!(
            openmls_welcome_references_key_package(
                &addition.welcome_bytes,
                &unrelated.key_package_bytes,
            ),
            Ok(false)
        );
        assert!(openmls_welcome_references_key_package(
            b"not-an-openmls-welcome",
            &admitted.key_package_bytes,
        )
        .is_err());
    }
}

pub fn validate_openmls_commit(
    current_group: &OpenMlsCanonicalGroupState,
    commit_bytes: &[u8],
) -> Result<OpenMlsValidatedCommit, EnvelopeCryptoError> {
    crate::validate_openmls_canonical_group_state(current_group)?;
    if commit_bytes.is_empty() {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }

    let mut reloaded = crate::load_openmls_group_from_canonical_state(current_group)?;
    let processed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let message = MlsMessageIn::tls_deserialize_exact(commit_bytes).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoReceivedCommitMessageDecode.rejection(error),
            )
        })?;
        let protocol_message = message.try_into_protocol_message().map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_received_commit_protocol_convert(
                    error,
                ),
            )
        })?;
        reloaded.with_group_mut(|provider, group| {
            let own_leaf_index = group.own_leaf_index();
            let processed = group
                .process_message(provider, protocol_message)
                .map_err(|error| {
                    EnvelopeCryptoError::MlsLifecycleFailure(
                        crate::OpenMlsApplicationRejectionCode::crypto_received_commit_process(
                            error,
                        ),
                    )
                })?;
            let own_commit = matches!(
                processed.content(),
                ProcessedMessageContent::StagedCommitMessage(_)
                    | ProcessedMessageContent::OwnPendingCommit
            ) && matches!(processed.sender(), Sender::Member(sender) if *sender == own_leaf_index);
            if own_commit {
                return Err(EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::CryptoReceivedCommitProcessInvalidCommitOwnCommit,
                ));
            }
            Ok(processed)
        })
    }))
    .map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_received_commit_panic(error),
        )
    })??;
    let closure_aad = processed.aad();
    let closure = if closure_aad.is_empty() {
        None
    } else {
        let marker = OpenMlsSpaceClosureMarker::from_bytes(closure_aad)?;
        if marker.scope_id() != current_group.scope_id
            || current_group.epoch.checked_add(1) != Some(marker.closed_at_epoch())
        {
            return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
        }
        let Sender::Member(sender) = processed.sender() else {
            return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
        };
        let committer = reloaded
            .group()
            .member_at(*sender)
            .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
        Some(OpenMlsAuthenticatedSpaceClosure {
            marker,
            committer_mls_signature_key: committer.signature_key,
            committer_credential_bytes: processed.credential().serialized_content().to_vec(),
            parent_epoch: current_group.epoch,
        })
    };
    let staged_commit = match processed.into_content() {
        ProcessedMessageContent::StagedCommitMessage(staged_commit) => staged_commit,
        _ => return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed),
    };
    let update_path_present = staged_commit.update_path_leaf_node().is_some();

    let removal_proposals = staged_commit
        .queued_proposals()
        .filter_map(|queued| match queued.proposal() {
            Proposal::Remove(remove) => Some((queued.sender(), remove.removed())),
            Proposal::SelfRemove => match queued.sender() {
                Sender::Member(sender) => Some((queued.sender(), *sender)),
                _ => None,
            },
            _ => None,
        })
        .map(|(sender, removed)| {
            let Sender::Member(sender) = sender else {
                return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
            };
            let sender = reloaded
                .group()
                .member_at(*sender)
                .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
            let removed = reloaded
                .group()
                .member_at(removed)
                .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
            Ok(OpenMlsRemovalProposal {
                sender_mls_signature_key: sender.signature_key,
                removed_mls_signature_key: removed.signature_key,
            })
        })
        .collect::<Result<Vec<_>, EnvelopeCryptoError>>()?;

    if let Some(closure) = &closure {
        let expected = reloaded
            .group()
            .members()
            .filter(|member| member.signature_key != closure.committer_mls_signature_key)
            .map(|member| member.signature_key)
            .collect::<std::collections::BTreeSet<_>>();
        let actual = removal_proposals
            .iter()
            .map(|proposal| proposal.removed_mls_signature_key.clone())
            .collect::<std::collections::BTreeSet<_>>();
        if actual != expected
            || actual.len() != removal_proposals.len()
            || removal_proposals.iter().any(|proposal| {
                proposal.sender_mls_signature_key != closure.committer_mls_signature_key
            })
            || staged_commit
                .queued_proposals()
                .any(|proposal| !matches!(proposal.proposal(), Proposal::Remove(_)))
        {
            return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
        }
    }

    Ok(OpenMlsValidatedCommit {
        current_scope_id: current_group.scope_id.clone(),
        current_epoch: current_group.epoch,
        reloaded,
        staged_commit,
        removal_proposals,
        closure,
        update_path_present,
    })
}

pub fn merge_validated_openmls_commit(
    validated: OpenMlsValidatedCommit,
) -> Result<OpenMlsProcessedCommit, EnvelopeCryptoError> {
    let OpenMlsValidatedCommit {
        current_scope_id,
        current_epoch,
        mut reloaded,
        staged_commit,
        update_path_present,
        closure,
        ..
    } = validated;
    reloaded.with_group_mut(|provider, group| {
        group
            .merge_staged_commit(provider, *staged_commit)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_received_commit_merge(error),
                )
            })
    })?;
    let next_epoch = reloaded.group().epoch().as_u64();
    if next_epoch != current_epoch.saturating_add(1) {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }

    if !reloaded.group().is_active() {
        return Ok(OpenMlsProcessedCommit::SelfRemoved {
            epoch: next_epoch,
            closure,
        });
    }

    Ok(OpenMlsProcessedCommit::Active {
        group: OpenMlsCanonicalGroupState {
            scope_id: current_scope_id.clone(),
            epoch: next_epoch,
            serialized_group_state: persist_openmls_group_state(
                &current_scope_id,
                reloaded.provider(),
            )?,
        },
        update_path_present,
        closure,
    })
}

#[cfg(any(test, feature = "test-support"))]
pub fn process_openmls_commit(
    current_group: &OpenMlsCanonicalGroupState,
    commit_bytes: &[u8],
) -> Result<OpenMlsProcessedCommit, EnvelopeCryptoError> {
    merge_validated_openmls_commit(validate_openmls_commit(current_group, commit_bytes)?)
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_support_openmls_commit_with_terminal_aad(
    current_epoch: &OpenMlsPersistedEpoch,
    terminal_marker: Option<&OpenMlsSpaceClosureMarker>,
    removed_signature_keys: &[Vec<u8>],
    added_key_package: Option<&[u8]>,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let aad = terminal_marker
        .map(OpenMlsSpaceClosureMarker::to_bytes)
        .transpose()?
        .unwrap_or_default();
    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let signer = openmls_membership_signer(&reloaded)?;
    let removed = reloaded
        .group()
        .members()
        .filter(|member| removed_signature_keys.contains(&member.signature_key))
        .map(|member| member.index)
        .collect::<Vec<_>>();
    let added = added_key_package
        .map(|bytes| deserialize_openmls_key_package(bytes, reloaded.provider()))
        .transpose()?;
    reloaded.with_group_mut(|provider, group| {
        group.set_aad(aad);
        let bundle = group
            .commit_builder()
            .propose_removals(removed)
            .propose_adds(added)
            .load_psks(provider.storage())
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_test_terminal_commit_psk_load(
                        error,
                    ),
                )
            })?
            .build(provider.rand(), provider.crypto(), &signer, |_| true)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_test_terminal_commit_build(
                        error,
                    ),
                )
            })?
            .stage_commit(provider)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_test_terminal_commit_stage(
                        error,
                    ),
                )
            })?;
        bundle.commit().tls_serialize_detached().map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoTestTerminalCommitEncode.rejection(error),
            )
        })
    })
}

pub fn openmls_leaf_hpke_public_key_for_signing_key(
    group: &OpenMlsCanonicalGroupState,
    signing_public_key: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    if signing_public_key.is_empty() {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    let reloaded = crate::load_openmls_group_from_canonical_state(group)?;
    let hpke_public_key = reloaded
        .group()
        .members()
        .find(|member| member.signature_key.as_slice() == signing_public_key)
        .ok_or(EnvelopeCryptoError::InvalidKeyPackageBinding)?
        .encryption_key
        .tls_serialize_detached()
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoMemberLeafHpkeKeyEncode.rejection(error),
            )
        })?;
    Ok(hpke_public_key)
}

fn openmls_membership_signer(
    reloaded: &crate::ReloadedOpenMlsGroupState,
) -> Result<SignatureKeyPair, EnvelopeCryptoError> {
    let own_signature_key = reloaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?
        .signature_key()
        .as_slice()
        .to_vec();
    SignatureKeyPair::read(
        reloaded.provider().storage(),
        &own_signature_key,
        reloaded.group().ciphersuite().signature_algorithm(),
    )
    .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)
}

fn finish_openmls_membership_commit(
    current_epoch: &OpenMlsPersistedEpoch,
    reloaded: &mut crate::ReloadedOpenMlsGroupState,
) -> Result<(OpenMlsPersistedEpoch, OpenMlsVerifiedEpochAdvance), EnvelopeCryptoError> {
    reloaded.with_group_mut(|provider, group| {
        group.merge_pending_commit(provider).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_membership_pending_commit_merge(
                    error,
                ),
            )
        })
    })?;

    let exporter_secret = reloaded.exporter_secret_for_stream(&current_epoch.stream_id)?;
    let updated_epoch = persisted_epoch_from_group(
        &current_epoch.scope_id,
        &current_epoch.stream_id,
        reloaded.provider(),
        reloaded.group(),
        exporter_secret,
    )?;
    let epoch_advance = verified_openmls_epoch_advance(
        current_epoch.copy_for_epoch_transition(),
        updated_epoch.copy_for_epoch_transition(),
    )?;
    Ok((updated_epoch, epoch_advance))
}

pub fn close_openmls_group(
    current_epoch: &OpenMlsPersistedEpoch,
    space_id: &str,
    author_signing_public_key: &[u8],
    active_signature_keys: &[Vec<u8>],
) -> Result<OpenMlsRemoveMembersResult, EnvelopeCryptoError> {
    let marker = OpenMlsSpaceClosureMarker::new(
        space_id,
        &current_epoch.scope_id,
        current_epoch
            .epoch
            .checked_add(1)
            .ok_or(EnvelopeCryptoError::InvalidEpoch)?,
    )?;
    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let own_leaf = reloaded
        .group()
        .own_leaf()
        .ok_or(EnvelopeCryptoError::OpenMlsLifecycleFailed)?;
    if own_leaf.signature_key().as_slice() != author_signing_public_key
        || reloaded.group().pending_proposals().next().is_some()
        || reloaded.group().pending_commit().is_some()
    {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let members = reloaded.group().members().collect::<Vec<_>>();
    let canonical_keys = active_signature_keys
        .iter()
        .map(Vec::as_slice)
        .collect::<std::collections::BTreeSet<_>>();
    let tree_keys = members
        .iter()
        .map(|member| member.signature_key.as_slice())
        .collect::<std::collections::BTreeSet<_>>();
    if canonical_keys.len() != active_signature_keys.len()
        || tree_keys.len() != members.len()
        || canonical_keys != tree_keys
    {
        return Err(EnvelopeCryptoError::ParticipantNotGranted);
    }
    let removed_leaf_indexes = members
        .iter()
        .filter(|member| member.signature_key != author_signing_public_key)
        .map(|member| member.index)
        .collect::<Vec<_>>();
    let signer = openmls_membership_signer(&reloaded)?;
    let marker_bytes = marker.to_bytes()?;
    let commit_bytes = reloaded.with_group_mut(|provider, group| {
        group.set_aad(marker_bytes);
        if removed_leaf_indexes.is_empty() {
            let bundle = group
                .self_update(provider, &signer, LeafNodeParameters::default())
                .map_err(|error| {
                    EnvelopeCryptoError::MlsLifecycleFailure(
                        crate::OpenMlsApplicationRejectionCode::crypto_closure_self_update_create(
                            error,
                        ),
                    )
                })?;
            if bundle.welcome().is_some() {
                return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
            }
            bundle.commit().tls_serialize_detached().map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::TlsCodecFailureSite::CryptoClosureSelfUpdateCommitEncode
                        .rejection(error),
                )
            })
        } else {
            let (commit, welcome, _) = group
                .remove_members(provider, &signer, &removed_leaf_indexes)
                .map_err(|error| {
                    EnvelopeCryptoError::MlsLifecycleFailure(
                        crate::OpenMlsApplicationRejectionCode::crypto_closure_removal_create(
                            error,
                        ),
                    )
                })?;
            if welcome.is_some() {
                return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
            }
            commit.tls_serialize_detached().map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::TlsCodecFailureSite::CryptoClosureRemovalCommitEncode.rejection(error),
                )
            })
        }
    })?;
    let (updated_epoch, epoch_advance) =
        finish_openmls_membership_commit(current_epoch, &mut reloaded)?;
    let remaining = reloaded.group().members().collect::<Vec<_>>();
    if !matches!(remaining.as_slice(), [member] if member.signature_key == author_signing_public_key)
    {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    Ok(OpenMlsRemoveMembersResult {
        commit_bytes,
        updated_epoch,
        epoch_advance,
        removed_member_count: removed_leaf_indexes.len(),
    })
}

pub fn remove_members_from_openmls_group(
    current_epoch: &OpenMlsPersistedEpoch,
    removed_signature_keys: &[Vec<u8>],
) -> Result<OpenMlsRemoveMembersResult, EnvelopeCryptoError> {
    if removed_signature_keys.is_empty() || removed_signature_keys.iter().any(|key| key.is_empty())
    {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }

    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let signer = openmls_membership_signer(&reloaded)?;
    let requested_removed_signature_keys = removed_signature_keys
        .iter()
        .map(|key| key.as_slice())
        .collect::<Vec<_>>();
    let member_signature_keys = reloaded
        .group()
        .members()
        .map(|member| (member.signature_key.as_slice().to_vec(), member.index))
        .collect::<Vec<_>>();
    if reloaded.group().own_leaf().is_some_and(|leaf| {
        requested_removed_signature_keys
            .iter()
            .any(|removed| leaf.signature_key().as_slice() == *removed)
    }) {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let mut removed_leaf_indexes = Vec::new();
    for requested_key in requested_removed_signature_keys {
        let Some((_, index)) = member_signature_keys
            .iter()
            .find(|(member_key, _)| member_key.as_slice() == requested_key)
        else {
            return Err(EnvelopeCryptoError::ParticipantNotGranted);
        };
        if removed_leaf_indexes.contains(index) {
            return Err(EnvelopeCryptoError::ParticipantNotGranted);
        }
        removed_leaf_indexes.push(*index);
    }

    let (commit, _welcome, _group_info) = reloaded.with_group_mut(|provider, group| {
        group
            .remove_members(provider, &signer, &removed_leaf_indexes)
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_member_removal_create(error),
                )
            })
    })?;
    let commit_bytes = commit.tls_serialize_detached().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoMemberRemovalCommitEncode.rejection(error),
        )
    })?;
    let (updated_epoch, epoch_advance) =
        finish_openmls_membership_commit(current_epoch, &mut reloaded)?;

    Ok(OpenMlsRemoveMembersResult {
        commit_bytes,
        updated_epoch,
        epoch_advance,
        removed_member_count: removed_leaf_indexes.len(),
    })
}

pub fn self_update_openmls_group(
    current_epoch: &OpenMlsPersistedEpoch,
) -> Result<OpenMlsSelfUpdateResult, EnvelopeCryptoError> {
    let mut reloaded = crate::load_openmls_group_from_persisted_epoch(current_epoch)?;
    let signer = openmls_membership_signer(&reloaded)?;
    let commit = reloaded.with_group_mut(|provider, group| {
        group
            .self_update(provider, &signer, LeafNodeParameters::default())
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::OpenMlsApplicationRejectionCode::crypto_member_self_update_create(error),
                )
            })
    })?;
    let commit_bytes = commit.commit().tls_serialize_detached().map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::TlsCodecFailureSite::CryptoMemberSelfUpdateCommitEncode.rejection(error),
        )
    })?;
    let (updated_epoch, epoch_advance) =
        finish_openmls_membership_commit(current_epoch, &mut reloaded)?;
    Ok(OpenMlsSelfUpdateResult {
        commit_bytes,
        updated_epoch,
        epoch_advance,
    })
}

pub fn generate_openmls_key_package_bytes(
    participant_id: &str,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    generate_openmls_key_package_material(participant_id, KeyPackageReuse::SingleUse)
        .map(|mut material| std::mem::take(&mut material.key_package_bytes))
}

pub fn generate_openmls_key_package_material(
    participant_id: &str,
    reuse: KeyPackageReuse,
) -> Result<OpenMlsKeyPackageMaterial, EnvelopeCryptoError> {
    if participant_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyParticipantId);
    }

    let provider = FacetsOpenMlsProvider::new()?;
    let (credential, signer) = generate_openmls_credential(
        participant_id.as_bytes().to_vec(),
        FACETS_OPENMLS_CIPHERSUITE,
        &provider,
    )?;
    let key_package = generate_openmls_key_package(
        FACETS_OPENMLS_CIPHERSUITE,
        &provider,
        &signer,
        credential,
        reuse,
    )?;

    let key_package_bytes =
        key_package
            .key_package()
            .tls_serialize_detached()
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::TlsCodecFailureSite::CryptoKeyPackageMaterialEncode.rejection(error),
                )
            })?;
    let provider_state_bytes = std::mem::take(&mut *serialize_openmls_provider_storage(&provider)?);
    Ok(OpenMlsKeyPackageMaterial {
        key_package_bytes,
        provider_state_bytes,
    })
}

pub fn generate_openmls_key_package_bytes_for_device_signer(
    participant_id: &str,
    signer: &OpenMlsDeviceSigningKeyPair,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    generate_openmls_key_package_material_for_device_signer(participant_id, signer)
        .map(|mut material| std::mem::take(&mut material.key_package_bytes))
}

pub fn generate_openmls_key_package_material_for_device_signer(
    participant_id: &str,
    signer: &OpenMlsDeviceSigningKeyPair,
) -> Result<OpenMlsKeyPackageMaterial, EnvelopeCryptoError> {
    if participant_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyParticipantId);
    }
    if signer.public_key().is_empty() || signer.private_key().is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    let provider = FacetsOpenMlsProvider::new()?;
    let signer = SignatureKeyPair::from_raw(
        FACETS_OPENMLS_CIPHERSUITE.signature_algorithm(),
        signer.private_key().to_vec(),
        signer.public_key().to_vec(),
    );
    signer.store(provider.storage()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsMemoryStorageFailureSite::CryptoDeviceKeyPackageSignerStore
                .rejection(error),
        )
    })?;
    let key_package = generate_openmls_key_package(
        FACETS_OPENMLS_CIPHERSUITE,
        &provider,
        &signer,
        CredentialWithKey {
            credential: BasicCredential::new(participant_id.as_bytes().to_vec()).into(),
            signature_key: signer.public().into(),
        },
        KeyPackageReuse::SingleUse,
    )?;

    let key_package_bytes =
        key_package
            .key_package()
            .tls_serialize_detached()
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::TlsCodecFailureSite::CryptoDeviceKeyPackageMaterialEncode
                        .rejection(error),
                )
            })?;
    let provider_state_bytes = std::mem::take(&mut *serialize_openmls_provider_storage(&provider)?);
    Ok(OpenMlsKeyPackageMaterial {
        key_package_bytes,
        provider_state_bytes,
    })
}

pub fn generate_openmls_key_package_bytes_for_certified_device(
    participant_id: &str,
    leaf_signer: &OpenMlsDeviceSigningKeyPair,
    device_identity_certificate_bytes: Vec<u8>,
    mls_leaf_certificate_bytes: Vec<u8>,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    generate_openmls_key_package_material_for_certified_device(
        participant_id,
        leaf_signer,
        device_identity_certificate_bytes,
        mls_leaf_certificate_bytes,
        KeyPackageReuse::SingleUse,
    )
    .map(|mut material| std::mem::take(&mut material.key_package_bytes))
}

pub fn generate_openmls_key_package_material_for_certified_device(
    participant_id: &str,
    leaf_signer: &OpenMlsDeviceSigningKeyPair,
    device_identity_certificate_bytes: Vec<u8>,
    mls_leaf_certificate_bytes: Vec<u8>,
    reuse: KeyPackageReuse,
) -> Result<OpenMlsKeyPackageMaterial, EnvelopeCryptoError> {
    if participant_id.trim().is_empty() {
        return Err(EnvelopeCryptoError::EmptyParticipantId);
    }
    if leaf_signer.public_key().is_empty() || leaf_signer.private_key().is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    let credential_bytes = encode_facets_mls_credential_chain(FacetsMlsCredentialChain {
        device_identity_certificate_bytes,
        mls_leaf_certificate_bytes,
    })
    .map_err(|error| {
        EnvelopeCryptoError::MlsCertifiedKeyPackageCredentialChainEncoding(Box::new(error))
    })?;
    let provider = FacetsOpenMlsProvider::new()?;
    let signer = SignatureKeyPair::from_raw(
        FACETS_OPENMLS_CIPHERSUITE.signature_algorithm(),
        leaf_signer.private_key().to_vec(),
        leaf_signer.public_key().to_vec(),
    );
    signer.store(provider.storage()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsMemoryStorageFailureSite::CryptoCertifiedKeyPackageSignerStore
                .rejection(error),
        )
    })?;
    let key_package = generate_openmls_key_package(
        FACETS_OPENMLS_CIPHERSUITE,
        &provider,
        &signer,
        CredentialWithKey {
            credential: Credential::new(facets_mls_credential_type(), credential_bytes),
            signature_key: signer.public().into(),
        },
        reuse,
    )?;

    let key_package_bytes =
        key_package
            .key_package()
            .tls_serialize_detached()
            .map_err(|error| {
                EnvelopeCryptoError::MlsLifecycleFailure(
                    crate::TlsCodecFailureSite::CryptoCertifiedKeyPackageMaterialEncode
                        .rejection(error),
                )
            })?;
    let provider_state_bytes = std::mem::take(&mut *serialize_openmls_provider_storage(&provider)?);
    Ok(OpenMlsKeyPackageMaterial {
        key_package_bytes,
        provider_state_bytes,
    })
}

pub fn validate_openmls_key_package_signing_public_key(
    key_package_bytes: &[u8],
    expected_signing_public_key: &[u8],
) -> Result<(), EnvelopeCryptoError> {
    if expected_signing_public_key.is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }

    let provider = FacetsOpenMlsProvider::new()?;
    let key_package = deserialize_openmls_key_package(key_package_bytes, &provider)?;
    if key_package.leaf_node().signature_key().as_slice() != expected_signing_public_key {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }

    Ok(())
}

pub fn validate_openmls_key_package_facets_credential_chain(
    key_package_bytes: &[u8],
    context: &FacetsMlsCredentialChainValidationContext,
) -> Result<OpenMlsKeyPackageCredentialVerification, EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    let key_package = deserialize_openmls_key_package(key_package_bytes, &provider)?;
    let leaf = key_package.leaf_node();
    let leaf_signing_public_key = leaf.signature_key().as_slice().to_vec();
    if leaf_signing_public_key != context.expected_mls_leaf_signing_public_key {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    let credential = leaf.credential();
    if credential.credential_type() != facets_mls_credential_type() {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    let credential_chain =
        verify_facets_mls_credential_chain(credential.serialized_content(), context)
            .map_err(map_certificate_error_to_key_package_error)?;
    Ok(OpenMlsKeyPackageCredentialVerification {
        leaf_signing_public_key,
        credential_chain,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenMlsKeyPackageTerms {
    pub last_resort: bool,
    pub not_before_unix_seconds: u64,
    pub not_after_unix_seconds: u64,
}

pub fn openmls_key_package_terms(
    key_package_bytes: &[u8],
) -> Result<OpenMlsKeyPackageTerms, EnvelopeCryptoError> {
    deserialize_openmls_key_package(key_package_bytes, &FacetsOpenMlsProvider::new()?).map(
        |key_package| OpenMlsKeyPackageTerms {
            last_resort: key_package.last_resort(),
            not_before_unix_seconds: key_package.life_time().not_before(),
            not_after_unix_seconds: key_package.life_time().not_after(),
        },
    )
}

pub fn unverified_identity_from_openmls_key_package(
    key_package_bytes: &[u8],
) -> Result<UnverifiedFacetsMlsCredentialIdentity, EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    let key_package = deserialize_openmls_key_package(key_package_bytes, &provider)?;
    let leaf = key_package.leaf_node();
    let credential = leaf.credential();
    if credential.credential_type() != facets_mls_credential_type() {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    let identity =
        unverified_identity_from_facets_mls_credential_chain(credential.serialized_content())
            .map_err(|error| {
                EnvelopeCryptoError::MlsKeyPackageCredentialIdentityDecode(Box::new(error))
            })?;
    if identity.mls_leaf_signing_public_key != leaf.signature_key().as_slice() {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    Ok(identity)
}

pub fn openmls_key_package_leaf_hpke_public_key(
    key_package_bytes: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    let key_package = deserialize_openmls_key_package(key_package_bytes, &provider)?;
    key_package
        .leaf_node()
        .encryption_key()
        .tls_serialize_detached()
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoKeyPackageLeafHpkeKeyEncode.rejection(error),
            )
        })
}

fn generate_openmls_credential(
    identity: Vec<u8>,
    ciphersuite: Ciphersuite,
    provider: &impl OpenMlsProvider<StorageProvider = openmls_memory_storage::MemoryStorage>,
) -> Result<(CredentialWithKey, SignatureKeyPair), EnvelopeCryptoError> {
    let credential = BasicCredential::new(identity);
    let signer = SignatureKeyPair::new(ciphersuite.signature_algorithm()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsCryptoFailureSite::CryptoCredentialSignerGenerate.rejection(error),
        )
    })?;
    signer.store(provider.storage()).map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsMemoryStorageFailureSite::CryptoCredentialSignerStore.rejection(error),
        )
    })?;

    Ok((
        CredentialWithKey {
            credential: credential.into(),
            signature_key: signer.public().into(),
        },
        signer,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPackageReuse {
    SingleUse,
    LastResort,
}

const KEY_PACKAGE_EXTRA_SKEW_SECONDS: u64 = 23 * 60 * 60;

fn generate_openmls_key_package(
    ciphersuite: Ciphersuite,
    provider: &impl OpenMlsProvider,
    signer: &SignatureKeyPair,
    credential_with_key: CredentialWithKey,
    reuse: KeyPackageReuse,
) -> Result<KeyPackageBundle, EnvelopeCryptoError> {
    let default = Lifetime::default();
    let builder = KeyPackage::builder()
        .leaf_node_capabilities(facets_openmls_capabilities())
        .key_package_lifetime(Lifetime::init(
            default
                .not_before()
                .saturating_sub(KEY_PACKAGE_EXTRA_SKEW_SECONDS),
            default
                .not_after()
                .saturating_sub(KEY_PACKAGE_EXTRA_SKEW_SECONDS),
        ));
    match reuse {
        KeyPackageReuse::SingleUse => builder,
        KeyPackageReuse::LastResort => builder.mark_as_last_resort(),
    }
    .build(ciphersuite, provider, signer, credential_with_key)
    .map_err(|error| {
        EnvelopeCryptoError::MlsLifecycleFailure(
            crate::OpenMlsApplicationRejectionCode::crypto_key_package_generate(error),
        )
    })
}

fn facets_openmls_capabilities() -> Capabilities {
    Capabilities::new(
        None,
        Some(&[FACETS_OPENMLS_CIPHERSUITE]),
        Some(&[ExtensionType::LastResort]),
        None,
        Some(&[CredentialType::Basic, facets_mls_credential_type()]),
    )
}

pub(crate) fn openmls_group_id_for_scope(scope_id: &str) -> GroupId {
    GroupId::from_slice(scope_id.as_bytes())
}

fn facets_openmls_group_create_config() -> MlsGroupCreateConfig {
    MlsGroupCreateConfig::builder()
        .ciphersuite(FACETS_OPENMLS_CIPHERSUITE)
        .capabilities(facets_openmls_capabilities())
        .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
        .padding_size(FACETS_OPENMLS_PADDING_SIZE)
        .max_past_epochs(1)
        .sender_ratchet_configuration(facets_openmls_sender_ratchet_configuration())
        .use_ratchet_tree_extension(true)
        .build()
}

fn facets_openmls_group_join_config() -> MlsGroupJoinConfig {
    MlsGroupJoinConfig::builder()
        .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
        .padding_size(FACETS_OPENMLS_PADDING_SIZE)
        .max_past_epochs(1)
        .sender_ratchet_configuration(facets_openmls_sender_ratchet_configuration())
        .use_ratchet_tree_extension(true)
        .build()
}

fn facets_openmls_sender_ratchet_configuration() -> SenderRatchetConfiguration {
    SenderRatchetConfiguration::new(
        FACETS_OPENMLS_OUT_OF_ORDER_TOLERANCE,
        FACETS_OPENMLS_MAXIMUM_FORWARD_DISTANCE,
    )
}

fn facets_mls_credential_type() -> CredentialType {
    CredentialType::Other(FACETS_MLS_CREDENTIAL_TYPE_ID)
}

fn map_certificate_error_to_key_package_error(
    _error: FacetsMlsCertificateError,
) -> EnvelopeCryptoError {
    EnvelopeCryptoError::InvalidKeyPackageBinding
}

fn persisted_epoch_from_group(
    scope_id: &str,
    stream_id: &str,
    provider: &impl OpenMlsProvider<StorageProvider = openmls_memory_storage::MemoryStorage>,
    group: &MlsGroup,
    exporter_secret: Vec<u8>,
) -> Result<OpenMlsPersistedEpoch, EnvelopeCryptoError> {
    Ok(OpenMlsPersistedEpoch {
        scope_id: scope_id.to_string(),
        stream_id: stream_id.to_string(),
        epoch: group.epoch().as_u64(),
        serialized_group_state: persist_openmls_group_state(scope_id, provider)?,
        exporter_secret: OpenMlsExporterSecret::from_bytes(exporter_secret)?,
    })
}

fn deserialize_openmls_key_package(
    key_package_bytes: &[u8],
    provider: &impl OpenMlsProvider,
) -> Result<KeyPackage, EnvelopeCryptoError> {
    let mut key_package_bytes = key_package_bytes;
    let key_package_in =
        KeyPackageIn::tls_deserialize(&mut key_package_bytes).map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::TlsCodecFailureSite::CryptoKeyPackageDecode.rejection(error),
            )
        })?;
    let key_package = key_package_in
        .validate(provider.crypto(), ProtocolVersion::Mls10)
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsApplicationRejectionCode::crypto_key_package_verify(error),
            )
        })?;
    if key_package.ciphersuite() != FACETS_OPENMLS_CIPHERSUITE {
        return Err(EnvelopeCryptoError::InvalidKeyPackageBinding);
    }
    Ok(key_package)
}

#[cfg(test)]
#[path = "space_closure_tests.rs"]
mod space_closure_tests;
