use super::{
    artifact_file_index,
    codec::{
        encode_plaintext_record, write_artifact_prefix, write_signed_record,
        RECORD_KIND_FILE_CHUNK, RECORD_KIND_IMAGE_CHUNK, RECORD_KIND_INDEX,
    },
    DataBackupArtifactError, DataBackupArtifactFileIndex, DataBackupArtifactIndex,
    DataBackupArtifactSummary, DataBackupArtifactWriteRequest, DataBackupFileChunkHeader,
    DataBackupImageChunkHeader, DATA_BACKUP_ARTIFACT_CHUNK_BYTES, DATA_BACKUP_ARTIFACT_VERSION,
};
use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use facets_crypto::Zeroizing;
use facets_crypto::{
    create_vault_backup_root, seal_vault_backup_envelope_with_root, sign_vault_backup_artifact,
    VaultBackupPredecessor, VaultBackupRootKey, VaultBackupRootSealRequest,
};
use std::io::{self, Write};

struct BackupSealAuthority {
    account_binding_id: String,
    vault_lineage_id: String,
    root_generation: u64,
    backup_root: VaultBackupRootKey,
    root_wraps: facets_crypto::VaultBackupRootWrapSet,
    root_wraps_digest_sha256: String,
    signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    device_authority_generation: u64,
    device_identity_certificate: Vec<u8>,
}

struct RecordSealContext<'a> {
    request: &'a DataBackupArtifactWriteRequest,
    authority: &'a BackupSealAuthority,
    manifest_digest_sha256: &'a str,
    image_digest_sha256: &'a str,
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub(crate) fn write_data_backup_artifact(
        &self,
        request: DataBackupArtifactWriteRequest,
        writer: &mut dyn Write,
    ) -> Result<DataBackupArtifactSummary, DataBackupArtifactError> {
        let image = self
            .capture_data_backup_image()
            .map_err(DataBackupArtifactError::SemanticImage)?;
        let image_bytes = serde_json::to_vec(&image)
            .map_err(|error| DataBackupArtifactError::json("backup-image-encode", error))?;
        let files = artifact_file_index(&image);
        let record_count = total_record_count(image_bytes.len(), &files)?;
        let image_digest_sha256 = facets_crypto::file_content_sha256_hex(&image_bytes);
        let authority = self.backup_seal_authority()?;
        let index = DataBackupArtifactIndex {
            format_version: DATA_BACKUP_ARTIFACT_VERSION,
            backup_id: request.backup_id.clone(),
            backup_generation: request.backup_generation,
            created_at_unix_ms: request.created_at_unix_ms,
            record_count,
            chunk_size_bytes: DATA_BACKUP_ARTIFACT_CHUNK_BYTES as u64,
            image_size_bytes: image_bytes.len() as u64,
            image_digest_sha256: image_digest_sha256.clone(),
            root_wraps: authority.root_wraps.clone(),
            files,
        };
        let index_bytes = serde_json::to_vec(&index)
            .map_err(|error| DataBackupArtifactError::json("backup-index-encode", error))?;
        let manifest_digest_sha256 = facets_crypto::file_content_sha256_hex(&index_bytes);
        let seal = RecordSealContext {
            request: &request,
            authority: &authority,
            manifest_digest_sha256: &manifest_digest_sha256,
            image_digest_sha256: &image_digest_sha256,
        };
        let mut artifact_size_bytes = write_artifact_prefix(writer, record_count)?;
        let index_record = encode_plaintext_record(RECORD_KIND_INDEX, &index, &[])?;
        artifact_size_bytes = artifact_size_bytes
            .checked_add(write_encrypted_record(writer, &seal, 0, index_record)?)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        let mut record_index = 1_u64;
        write_image_records(
            writer,
            &seal,
            &image_bytes,
            &mut record_index,
            &mut artifact_size_bytes,
        )?;
        for file in &index.files {
            write_file_records(
                self,
                writer,
                &seal,
                file,
                &image
                    .spaces
                    .iter()
                    .find(|space| space.source_space_id == file.source_space_id)
                    .ok_or(DataBackupArtifactError::InvalidArtifact)?
                    .projects,
                &mut record_index,
                &mut artifact_size_bytes,
            )?;
        }
        if record_index != record_count {
            return Err(DataBackupArtifactError::SourceFileChanged);
        }
        Ok(DataBackupArtifactSummary {
            record_count,
            artifact_size_bytes,
            manifest_digest_sha256,
            image_digest_sha256,
        })
    }

    fn backup_seal_authority(&self) -> Result<BackupSealAuthority, DataBackupArtifactError> {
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
        let provider_context = self.host.backup_provider_context().map_err(|error| {
            DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-security-context-read",
                reason: error.reason(),
            }
        })?;
        if provider_context.account_subject != binding.account_id {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-security-context-validate",
                reason: "account-mismatch",
            });
        }
        let manifest = self
            .host
            .read_stable_bootstrap_manifest()
            .map_err(|error| DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-read",
                reason: error.reason(),
            })?
            .ok_or(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-read",
                reason: "manifest-unavailable",
            })?;
        if manifest.revoked {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-validate",
                reason: "manifest-revoked",
            });
        }
        if manifest.account_subject != binding.account_id {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-validate",
                reason: "account-mismatch",
            });
        }
        if manifest.vault_id != binding.vault_id {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-validate",
                reason: "vault-mismatch",
            });
        }
        if manifest.device_binding_id != provider_context.device_binding_id {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-validate",
                reason: "device-mismatch",
            });
        }
        let root_generation = manifest
            .wraps
            .iter()
            .map(|wrap| wrap.root_generation)
            .max()
            .ok_or(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-vault-manifest-generation",
                reason: "root-generation-unavailable",
            })?;
        let account_binding_id = binding.account_id.clone();
        let vault_lineage_id = manifest.lineage_id.clone();
        let (backup_root, root_wraps, root_wraps_digest_sha256, account_binding_public_key) = self
            .host
            .with_host_local_root(|local_root| {
                if facets_crypto::compute_vault_lineage_id(local_root) != vault_lineage_id {
                    return Err(DataBackupArtifactError::AuthorityUnavailable {
                        operation: "backup-vault-lineage-validate",
                        reason: "vault-lineage-mismatch",
                    });
                }
                let context = facets_crypto::VaultBackupRootContext {
                    account_binding_id: account_binding_id.clone(),
                    vault_lineage_id: vault_lineage_id.clone(),
                    root_generation,
                };
                let (backup_root, wraps) = create_vault_backup_root(local_root, &context)
                    .map_err(super::map_crypto_error)?;
                let digest = wraps.digest_sha256().map_err(super::map_crypto_error)?;
                Ok((
                    backup_root,
                    wraps,
                    digest,
                    facets_crypto::account_binding_public_key_bytes(local_root),
                ))
            })
            .map_err(|error| DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-local-root-read",
                reason: error.reason.as_str(),
            })??;
        let device = self
            .host
            .load_local_backup_signing_authority(
                &binding.account_id,
                &binding.device_id,
                &provider_context.device_binding_id,
                self.authority.state(),
            )
            .map_err(|error| DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-device-certificate-read",
                reason: error.reason(),
            })?;
        if device.account_binding_public_key() != account_binding_public_key {
            return Err(DataBackupArtifactError::AuthorityUnavailable {
                operation: "backup-device-certificate-validate",
                reason: "account-binding-key-mismatch",
            });
        }
        let (
            device_identity_certificate,
            _device_account_binding_public_key,
            device_authority_generation,
            signer,
        ) = device.into_backup_signing_parts();
        Ok(BackupSealAuthority {
            account_binding_id,
            vault_lineage_id,
            root_generation,
            backup_root,
            root_wraps,
            root_wraps_digest_sha256,
            signer,
            device_authority_generation,
            device_identity_certificate,
        })
    }
}

fn total_record_count(
    image_size_bytes: usize,
    files: &[DataBackupArtifactFileIndex],
) -> Result<u64, DataBackupArtifactError> {
    let mut count = 1_u64
        .checked_add(chunk_count(image_size_bytes as u64))
        .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    for file in files {
        count = count
            .checked_add(chunk_count(file.file.plaintext_size_bytes))
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    }
    Ok(count)
}

fn chunk_count(size_bytes: u64) -> u64 {
    size_bytes
        .max(1)
        .div_ceil(DATA_BACKUP_ARTIFACT_CHUNK_BYTES as u64)
}

fn write_image_records(
    writer: &mut dyn Write,
    seal: &RecordSealContext<'_>,
    image_bytes: &[u8],
    record_index: &mut u64,
    artifact_size_bytes: &mut u64,
) -> Result<(), DataBackupArtifactError> {
    let mut offset = 0_usize;
    loop {
        let end = offset
            .saturating_add(DATA_BACKUP_ARTIFACT_CHUNK_BYTES)
            .min(image_bytes.len());
        let final_chunk = end == image_bytes.len();
        let header = DataBackupImageChunkHeader {
            record_index: *record_index,
            offset_bytes: offset as u64,
            total_size_bytes: image_bytes.len() as u64,
            final_chunk,
        };
        let bytes = image_bytes
            .get(offset..end)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        let plaintext = encode_plaintext_record(RECORD_KIND_IMAGE_CHUNK, &header, bytes)?;
        *artifact_size_bytes = artifact_size_bytes
            .checked_add(write_encrypted_record(
                writer,
                seal,
                *record_index,
                plaintext,
            )?)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        *record_index = record_index
            .checked_add(1)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        if final_chunk {
            return Ok(());
        }
        offset = end;
    }
}

fn write_file_records<H: BackupRuntimeHost + ?Sized>(
    runtime: &RuntimeBackup<'_, H>,
    writer: &mut dyn Write,
    seal: &RecordSealContext<'_>,
    file: &DataBackupArtifactFileIndex,
    projects: &[crate::DataBackupProject],
    record_index: &mut u64,
    artifact_size_bytes: &mut u64,
) -> Result<(), DataBackupArtifactError> {
    let mut emitter = FileRecordEmitter {
        writer,
        seal,
        file,
        record_index,
        artifact_size_bytes,
        buffer: Vec::with_capacity(DATA_BACKUP_ARTIFACT_CHUNK_BYTES),
        observed_size_bytes: 0,
        emitted_final_chunk: false,
        failure: None,
    };
    let result = runtime
        .host
        .write_file_plaintext_to_writer(&file.file.source_file_id, &mut emitter);
    if let Some(error) = emitter.failure.take() {
        return Err(error);
    }
    let manifest = result.map_err(DataBackupArtifactError::SourceFileUnavailable)?;
    emitter.finish()?;
    if manifest.file_id != file.file.source_file_id
        || manifest.space_id != file.source_space_id
        || crate::backup::project_id_in_backup_space(manifest.source_project_id, projects)
            != file.file.source_project_id
        || manifest.display_name != file.file.display_name
        || manifest.declared_media_type != file.file.declared_media_type
        || manifest.extension_hint != file.file.extension_hint
        || manifest.plaintext_size_bytes != file.file.plaintext_size_bytes
    {
        return Err(DataBackupArtifactError::SourceFileChanged);
    }
    Ok(())
}

struct FileRecordEmitter<'a, 'b> {
    writer: &'a mut dyn Write,
    seal: &'a RecordSealContext<'b>,
    file: &'a DataBackupArtifactFileIndex,
    record_index: &'a mut u64,
    artifact_size_bytes: &'a mut u64,
    buffer: Vec<u8>,
    observed_size_bytes: u64,
    emitted_final_chunk: bool,
    failure: Option<DataBackupArtifactError>,
}

impl FileRecordEmitter<'_, '_> {
    fn emit(&mut self, final_chunk: bool) -> Result<(), DataBackupArtifactError> {
        let chunk_size = self.buffer.len() as u64;
        let offset_bytes = self
            .observed_size_bytes
            .checked_sub(chunk_size)
            .ok_or(DataBackupArtifactError::SourceFileChanged)?;
        let header = DataBackupFileChunkHeader {
            record_index: *self.record_index,
            source_space_id: self.file.source_space_id.clone(),
            source_file_id: self.file.file.source_file_id.clone(),
            offset_bytes,
            total_size_bytes: self.file.file.plaintext_size_bytes,
            final_chunk,
        };
        let plaintext = encode_plaintext_record(RECORD_KIND_FILE_CHUNK, &header, &self.buffer)?;
        *self.artifact_size_bytes = self
            .artifact_size_bytes
            .checked_add(write_encrypted_record(
                self.writer,
                self.seal,
                *self.record_index,
                plaintext,
            )?)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        *self.record_index = self
            .record_index
            .checked_add(1)
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
        self.emitted_final_chunk = final_chunk;
        self.buffer.clear();
        Ok(())
    }

    fn finish(&mut self) -> Result<(), DataBackupArtifactError> {
        if self.observed_size_bytes != self.file.file.plaintext_size_bytes {
            return Err(DataBackupArtifactError::SourceFileChanged);
        }
        if !self.emitted_final_chunk {
            self.emit(true)?;
        }
        Ok(())
    }
}

impl Write for FileRecordEmitter<'_, '_> {
    fn write(&mut self, mut bytes: &[u8]) -> io::Result<usize> {
        if self.emitted_final_chunk {
            return Err(io::Error::other("backup-source-size-changed"));
        }
        let input_size = bytes.len();
        while !bytes.is_empty() {
            let available = DATA_BACKUP_ARTIFACT_CHUNK_BYTES - self.buffer.len();
            let take = available.min(bytes.len());
            let taken = bytes
                .get(..take)
                .ok_or_else(|| io::Error::other("backup-source-chunk-invalid"))?;
            self.buffer.extend_from_slice(taken);
            self.observed_size_bytes = self
                .observed_size_bytes
                .checked_add(take as u64)
                .ok_or_else(|| io::Error::other("backup-source-size-overflow"))?;
            if self.observed_size_bytes > self.file.file.plaintext_size_bytes {
                return Err(io::Error::other("backup-source-size-changed"));
            }
            bytes = bytes
                .get(take..)
                .ok_or_else(|| io::Error::other("backup-source-chunk-invalid"))?;
            if self.buffer.len() == DATA_BACKUP_ARTIFACT_CHUNK_BYTES {
                let final_chunk = self.observed_size_bytes == self.file.file.plaintext_size_bytes;
                if let Err(error) = self.emit(final_chunk) {
                    self.failure = Some(error);
                    return Err(io::Error::other("backup-artifact-write-failed"));
                }
            }
        }
        Ok(input_size)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_encrypted_record(
    writer: &mut dyn Write,
    seal: &RecordSealContext<'_>,
    record_index: u64,
    plaintext: Vec<u8>,
) -> Result<u64, DataBackupArtifactError> {
    let envelope = seal_vault_backup_envelope_with_root(
        &seal.authority.backup_root,
        VaultBackupRootSealRequest {
            backup_id: record_backup_id(&seal.request.backup_id, record_index),
            backup_generation: seal.request.backup_generation,
            created_at_unix_ms: seal.request.created_at_unix_ms,
            account_binding_id: seal.authority.account_binding_id.clone(),
            vault_lineage_id: seal.authority.vault_lineage_id.clone(),
            root_generation: seal.authority.root_generation,
            predecessor: clone_predecessor(&seal.request.predecessor),
            root_wraps_digest_sha256: seal.authority.root_wraps_digest_sha256.clone(),
            store_schema_version: DATA_BACKUP_ARTIFACT_VERSION as u32,
            export_format_version: DATA_BACKUP_ARTIFACT_VERSION as u32,
            manifest_digest_sha256: seal.manifest_digest_sha256.to_string(),
            frontier_digest_sha256: seal.image_digest_sha256.to_string(),
            plaintext: Zeroizing::new(plaintext),
        },
    )
    .map_err(super::map_crypto_error)?;
    let signed = sign_vault_backup_artifact(
        envelope,
        seal.authority.device_authority_generation,
        seal.authority.device_identity_certificate.clone(),
        &seal.authority.signer,
    )
    .map_err(super::map_crypto_error)?;
    write_signed_record(writer, &signed)
}

pub(super) fn record_backup_id(backup_id: &str, record_index: u64) -> String {
    format!("{backup_id}:record:{record_index}")
}

fn clone_predecessor(predecessor: &VaultBackupPredecessor) -> VaultBackupPredecessor {
    VaultBackupPredecessor {
        backup_id: predecessor.backup_id.clone(),
        backup_generation: predecessor.backup_generation,
        ciphertext_sha256: predecessor.ciphertext_sha256.clone(),
    }
}

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn backup_write_data_backup_artifact_for_test(
        &self,
        request: DataBackupArtifactWriteRequest,
        writer: &mut dyn Write,
    ) -> Result<DataBackupArtifactSummary, DataBackupArtifactError> {
        self.write_data_backup_artifact(request, writer)
    }
}
