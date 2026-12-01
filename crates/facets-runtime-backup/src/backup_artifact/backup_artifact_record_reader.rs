use super::{
    artifact_file_index,
    codec::{
        decode_plaintext_record, ensure_eof, read_artifact_prefix, read_signed_record,
        RECORD_KIND_FILE_CHUNK, RECORD_KIND_IMAGE_CHUNK, RECORD_KIND_INDEX,
    },
    writer::record_backup_id,
    DataBackupArtifactError, DataBackupArtifactFileIndex, DataBackupArtifactIndex,
    DataBackupArtifactRead, DataBackupFileChunk, DataBackupFileChunkHeader, DataBackupImage,
    DataBackupImageChunkHeader, DATA_BACKUP_ARTIFACT_CHUNK_BYTES, DATA_BACKUP_ARTIFACT_VERSION,
};
use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use facets_crypto::{
    derive_vault_backup_root, open_vault_backup_envelope_with_root, verify_vault_backup_artifact,
    SignedVaultBackupArtifact, VaultBackupEnvelopeHeader, VaultBackupOpenExpectation,
    VaultBackupRootContext, VaultBackupRootKey,
};
use std::io::Read;

struct BackupOpenAuthority {
    account_binding_id: String,
    account_binding_public_key: Vec<u8>,
    vault_lineage_id: String,
    backup_root: VaultBackupRootKey,
}

#[derive(Clone)]
struct CommonRecordHeader {
    backup_id: String,
    backup_generation: u64,
    created_at_unix_ms: u64,
    root_generation: u64,
    predecessor: facets_crypto::VaultBackupPredecessor,
    root_wraps_digest_sha256: String,
    manifest_digest_sha256: String,
    image_digest_sha256: String,
    device_authority_generation: u64,
    device_identity_certificate: Vec<u8>,
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub(crate) fn validate_data_backup_artifact(
        &self,
        reader: &mut dyn Read,
    ) -> Result<DataBackupImage, DataBackupArtifactError> {
        self.read_data_backup_artifact(reader, &mut |_| Ok(()))
    }

    pub(crate) fn read_data_backup_artifact(
        &self,
        reader: &mut dyn Read,
        on_file_chunk: &mut dyn FnMut(DataBackupFileChunk) -> Result<(), DataBackupArtifactError>,
    ) -> Result<DataBackupImage, DataBackupArtifactError> {
        self.read_data_backup_artifact_with_metadata(reader, on_file_chunk)
            .map(|artifact| artifact.image)
    }

    pub(crate) fn read_data_backup_artifact_with_metadata(
        &self,
        reader: &mut dyn Read,
        on_file_chunk: &mut dyn FnMut(DataBackupFileChunk) -> Result<(), DataBackupArtifactError>,
    ) -> Result<DataBackupArtifactRead, DataBackupArtifactError> {
        let outer_record_count = read_artifact_prefix(reader)?;
        let first = read_signed_record(reader)?;
        let authority = self.backup_open_authority(&first.envelope.header)?;
        let first_plaintext = open_record(&first, &authority, None, 0)?;
        let (index, remaining) = decode_plaintext_record::<DataBackupArtifactIndex>(
            &first_plaintext,
            RECORD_KIND_INDEX,
        )?;
        if !remaining.is_empty() {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        validate_index(&index, outer_record_count, &first)?;
        let canonical_index = serde_json::to_vec(&index)
            .map_err(|error| DataBackupArtifactError::json("backup-index-canonicalize", error))?;
        if facets_crypto::file_content_sha256_hex(&canonical_index)
            != first.envelope.header.manifest_digest_sha256
            || index
                .root_wraps
                .digest_sha256()
                .map_err(super::map_crypto_error)?
                != first.envelope.header.root_wraps_digest_sha256
        {
            return Err(DataBackupArtifactError::Crypto(
                facets_crypto::VaultBackupEnvelopeError::HashMismatch,
            ));
        }
        let common = CommonRecordHeader::from_artifact(&first)?;
        let mut record_index = 1_u64;
        let mut image_bytes = Vec::new();
        let image_record_count = chunk_count(index.image_size_bytes);
        for image_chunk_index in 0..image_record_count {
            let artifact = read_signed_record(reader)?;
            let plaintext = open_record(&artifact, &authority, Some(&common), record_index)?;
            let (header, bytes) = decode_plaintext_record::<DataBackupImageChunkHeader>(
                &plaintext,
                RECORD_KIND_IMAGE_CHUNK,
            )?;
            let expected_offset = image_bytes.len() as u64;
            let expected_final = image_chunk_index + 1 == image_record_count;
            if header.record_index != record_index
                || header.offset_bytes != expected_offset
                || header.total_size_bytes != index.image_size_bytes
                || header.final_chunk != expected_final
                || (!expected_final && bytes.len() != DATA_BACKUP_ARTIFACT_CHUNK_BYTES)
            {
                return Err(DataBackupArtifactError::InvalidArtifact);
            }
            image_bytes.extend_from_slice(bytes);
            record_index = record_index
                .checked_add(1)
                .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        }
        if image_bytes.len() as u64 != index.image_size_bytes
            || facets_crypto::file_content_sha256_hex(&image_bytes) != index.image_digest_sha256
            || index.image_digest_sha256 != common.image_digest_sha256
        {
            return Err(DataBackupArtifactError::Crypto(
                facets_crypto::VaultBackupEnvelopeError::HashMismatch,
            ));
        }
        let image = serde_json::from_slice::<DataBackupImage>(&image_bytes)
            .map_err(|error| DataBackupArtifactError::json("backup-image-decode", error))?;
        if artifact_file_index(&image) != index.files {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        for file in &index.files {
            read_file_records(
                reader,
                &authority,
                &common,
                file,
                &mut record_index,
                on_file_chunk,
            )?;
        }
        if record_index != outer_record_count {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        ensure_eof(reader)?;
        Ok(DataBackupArtifactRead {
            backup_id: common.backup_id,
            backup_generation: common.backup_generation,
            created_at_unix_ms: common.created_at_unix_ms,
            image,
        })
    }

    fn backup_open_authority(
        &self,
        header: &VaultBackupEnvelopeHeader,
    ) -> Result<BackupOpenAuthority, DataBackupArtifactError> {
        self.host.ensure_local_store_open().map_err(|error| {
            DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-local-store-open",
                reason: error.reason(),
            }
        })?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|error| {
                let _source_error = error;
                DataBackupArtifactError::AuthorityUnavailable {
                    operation: "backup-account-binding-lock",
                    reason: "lock-unavailable",
                }
            })?
            .clone()
            .ok_or(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-account-binding-read",
                reason: "binding-unavailable",
            })?;
        let account_binding_id = binding.account_id;
        let (vault_lineage_id, account_binding_public_key, backup_root) = self
            .host
            .with_host_local_root(|local_root| {
                let vault_lineage_id = facets_crypto::compute_vault_lineage_id(local_root);
                let account_binding_public_key =
                    facets_crypto::account_binding_public_key_bytes(local_root);
                let backup_root = derive_vault_backup_root(
                    local_root,
                    &VaultBackupRootContext {
                        account_binding_id: account_binding_id.clone(),
                        vault_lineage_id: vault_lineage_id.clone(),
                        root_generation: header.root_generation,
                    },
                )
                .map_err(super::map_crypto_error)?;
                Ok((vault_lineage_id, account_binding_public_key, backup_root))
            })
            .map_err(|error| DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-local-root-read",
                reason: error.reason.as_str(),
            })??;
        if header.account_binding_id != account_binding_id
            || header.vault_lineage_id != vault_lineage_id
        {
            return Err(DataBackupArtifactError::ForeignAccountArtifact);
        }
        Ok(BackupOpenAuthority {
            account_binding_id,
            account_binding_public_key,
            vault_lineage_id,
            backup_root,
        })
    }
}

fn read_file_records(
    reader: &mut dyn Read,
    authority: &BackupOpenAuthority,
    common: &CommonRecordHeader,
    file: &DataBackupArtifactFileIndex,
    record_index: &mut u64,
    on_file_chunk: &mut dyn FnMut(DataBackupFileChunk) -> Result<(), DataBackupArtifactError>,
) -> Result<(), DataBackupArtifactError> {
    let count = chunk_count(file.file.plaintext_size_bytes);
    let mut observed_size = 0_u64;
    for chunk_index in 0..count {
        let artifact = read_signed_record(reader)?;
        let plaintext = open_record(&artifact, authority, Some(common), *record_index)?;
        let (header, bytes) = decode_plaintext_record::<DataBackupFileChunkHeader>(
            &plaintext,
            RECORD_KIND_FILE_CHUNK,
        )?;
        let final_chunk = chunk_index + 1 == count;
        let next_size = observed_size
            .checked_add(bytes.len() as u64)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        if header.record_index != *record_index
            || header.source_space_id != file.source_space_id
            || header.source_file_id != file.file.source_file_id
            || header.offset_bytes != observed_size
            || header.total_size_bytes != file.file.plaintext_size_bytes
            || header.final_chunk != final_chunk
            || (!final_chunk && bytes.len() != DATA_BACKUP_ARTIFACT_CHUNK_BYTES)
            || next_size > file.file.plaintext_size_bytes
        {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        on_file_chunk(DataBackupFileChunk {
            source_space_id: header.source_space_id,
            source_file_id: header.source_file_id,
            offset_bytes: header.offset_bytes,
            total_size_bytes: header.total_size_bytes,
            bytes: bytes.to_vec(),
        })?;
        observed_size = next_size;
        *record_index = record_index
            .checked_add(1)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    }
    if observed_size != file.file.plaintext_size_bytes {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    Ok(())
}

fn open_record(
    artifact: &SignedVaultBackupArtifact,
    authority: &BackupOpenAuthority,
    common: Option<&CommonRecordHeader>,
    record_index: u64,
) -> Result<facets_crypto::Zeroizing<Vec<u8>>, DataBackupArtifactError> {
    verify_vault_backup_artifact(artifact, &authority.account_binding_public_key)
        .map_err(super::map_crypto_error)?;
    if let Some(common) = common {
        common.validate(artifact)?;
    }
    let header = &artifact.envelope.header;
    let backup_id = match common {
        Some(common) => common.backup_id.as_str(),
        None => header
            .backup_id
            .strip_suffix(":record:0")
            .filter(|value| !value.trim().is_empty())
            .ok_or(DataBackupArtifactError::InvalidArtifact)?,
    };
    if header.account_binding_id != authority.account_binding_id
        || header.vault_lineage_id != authority.vault_lineage_id
        || header.backup_id != record_backup_id(backup_id, record_index)
    {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    open_vault_backup_envelope_with_root(
        &authority.backup_root,
        &artifact.envelope,
        &VaultBackupOpenExpectation {
            account_binding_id: authority.account_binding_id.clone(),
            vault_lineage_id: authority.vault_lineage_id.clone(),
            min_backup_generation: header.backup_generation,
            root_generation: header.root_generation,
            store_schema_version: DATA_BACKUP_ARTIFACT_VERSION as u32,
            export_format_version: DATA_BACKUP_ARTIFACT_VERSION as u32,
            manifest_digest_sha256: header.manifest_digest_sha256.clone(),
            frontier_digest_sha256: header.frontier_digest_sha256.clone(),
        },
    )
    .map_err(super::map_crypto_error)
}

impl CommonRecordHeader {
    fn from_artifact(
        artifact: &SignedVaultBackupArtifact,
    ) -> Result<Self, DataBackupArtifactError> {
        let header = &artifact.envelope.header;
        let backup_id = header
            .backup_id
            .strip_suffix(":record:0")
            .filter(|value| !value.trim().is_empty())
            .ok_or(DataBackupArtifactError::InvalidArtifact)?
            .to_string();
        Ok(Self {
            backup_id,
            backup_generation: header.backup_generation,
            created_at_unix_ms: header.created_at_unix_ms,
            root_generation: header.root_generation,
            predecessor: facets_crypto::VaultBackupPredecessor {
                backup_id: header.predecessor.backup_id.clone(),
                backup_generation: header.predecessor.backup_generation,
                ciphertext_sha256: header.predecessor.ciphertext_sha256.clone(),
            },
            root_wraps_digest_sha256: header.root_wraps_digest_sha256.clone(),
            manifest_digest_sha256: header.manifest_digest_sha256.clone(),
            image_digest_sha256: header.frontier_digest_sha256.clone(),
            device_authority_generation: artifact.device_authority_generation,
            device_identity_certificate: artifact.device_identity_certificate.clone(),
        })
    }

    fn validate(
        &self,
        artifact: &SignedVaultBackupArtifact,
    ) -> Result<(), DataBackupArtifactError> {
        let header = &artifact.envelope.header;
        if header.backup_generation != self.backup_generation
            || header.created_at_unix_ms != self.created_at_unix_ms
            || header.root_generation != self.root_generation
            || header.predecessor != self.predecessor
            || header.root_wraps_digest_sha256 != self.root_wraps_digest_sha256
            || header.manifest_digest_sha256 != self.manifest_digest_sha256
            || header.frontier_digest_sha256 != self.image_digest_sha256
            || artifact.device_authority_generation != self.device_authority_generation
            || artifact.device_identity_certificate != self.device_identity_certificate
        {
            return Err(DataBackupArtifactError::InvalidArtifact);
        }
        Ok(())
    }
}

fn validate_index(
    index: &DataBackupArtifactIndex,
    outer_record_count: u64,
    first: &SignedVaultBackupArtifact,
) -> Result<(), DataBackupArtifactError> {
    if index.format_version != DATA_BACKUP_ARTIFACT_VERSION
        || index.backup_id.trim().is_empty()
        || index.backup_generation == 0
        || index.created_at_unix_ms == 0
        || index.record_count != outer_record_count
        || index.chunk_size_bytes != DATA_BACKUP_ARTIFACT_CHUNK_BYTES as u64
        || first.envelope.header.backup_id != record_backup_id(&index.backup_id, 0)
        || first.envelope.header.backup_generation != index.backup_generation
        || first.envelope.header.created_at_unix_ms != index.created_at_unix_ms
    {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    let expected = 1_u64
        .checked_add(chunk_count(index.image_size_bytes))
        .and_then(|base| {
            index.files.iter().try_fold(base, |count, file| {
                count.checked_add(chunk_count(file.file.plaintext_size_bytes))
            })
        })
        .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    if expected != index.record_count {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    Ok(())
}

fn chunk_count(size_bytes: u64) -> u64 {
    size_bytes
        .max(1)
        .div_ceil(DATA_BACKUP_ARTIFACT_CHUNK_BYTES as u64)
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn backup_validate_data_backup_artifact_for_test(
        &self,
        reader: &mut dyn Read,
    ) -> Result<DataBackupImage, DataBackupArtifactError> {
        self.validate_data_backup_artifact(reader)
    }
    #[cfg(feature = "test-support")]
    pub fn backup_read_data_backup_artifact_for_test(
        &self,
        reader: &mut dyn Read,
        on_file_chunk: &mut dyn FnMut(DataBackupFileChunk) -> Result<(), DataBackupArtifactError>,
    ) -> Result<DataBackupImage, DataBackupArtifactError> {
        self.read_data_backup_artifact(reader, on_file_chunk)
    }
}
