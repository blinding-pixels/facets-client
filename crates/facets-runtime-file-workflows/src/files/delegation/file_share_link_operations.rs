use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use facets_crypto::Zeroizing;
use facets_crypto::{ShareLinkAddress, ShareLinkMode, SharePayload};
use facets_store::{FileShareRevocationTarget, FileShareWork, NewFileShareLink};
use facets_sync::relay::transport::file_share_links::{
    CreateFileShareRequest, FileSharePreview, ListFileSharesRequest, RevokeFileShareRequest,
    RevokeFileSharesRequest, FILE_SHARE_MAX_EXPIRY_DAYS,
};

use super::super::object_broker_transport::ObjectBrokerClient;
use super::super::preview_policy::{share_view, ShareView};
use super::super::revision_delete::settle_revision_delete_attempt;
use super::super::tree_manifest_projection::FileContentFactsV1;
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::{FileAction, FilesRuntimeError};
use facets_runtime_foundation::FileShareLinkRefusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileShareAccess {
    View,
    Download,
}

pub struct CreateFileShareLinkRequest {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub access: FileShareAccess,
    pub expires_in_days: u32,
    pub password: Option<Zeroizing<String>>,
}

pub struct CreatedFileShareLink {
    pub share_id: String,
    pub url: Zeroizing<String>,
    pub expires_at_epoch_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileShareLinkSummary {
    pub share_id: String,
    pub access: FileShareAccess,
    pub has_password: bool,
    pub expires_at_epoch_seconds: i64,
    pub made_by_caller: bool,
    pub can_copy: bool,
    pub can_revoke: bool,
    pub revoking: bool,
}

const FILE_SHARE_CREATE_RETRY_MS: u64 = 60_000;

fn refused_for_good(error: &FilesRuntimeError) -> bool {
    matches!(
        error,
        FilesRuntimeError::RelayDenied(
            facets_sync::RelayErrorCode::InvalidRequest
                | facets_sync::RelayErrorCode::ScopeDenied
                | facets_sync::RelayErrorCode::ScopeClosed
                | facets_sync::RelayErrorCode::MemberRemoved
                | facets_sync::RelayErrorCode::EntitlementDenied
                | facets_sync::RelayErrorCode::Conflict
        )
    )
}

fn refused(refusal: FileShareLinkRefusal) -> FilesRuntimeError {
    FilesRuntimeError::ShareLink(refusal)
}

fn keys_unavailable(_error: facets_crypto::ShareLinkError) -> FilesRuntimeError {
    refused(FileShareLinkRefusal::KeysUnavailable)
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn create_file_share_link(
        &self,
        request: CreateFileShareLinkRequest,
    ) -> Result<CreatedFileShareLink, FilesRuntimeError> {
        if !(1..=FILE_SHARE_MAX_EXPIRY_DAYS).contains(&request.expires_in_days) {
            return Err(refused(FileShareLinkRefusal::ExpiryOutOfRange));
        }
        if request
            .password
            .as_ref()
            .is_some_and(|password| password.is_empty())
        {
            return Err(refused(FileShareLinkRefusal::PasswordUnusable));
        }
        self.require_remote_file_authority()?;
        let context = self
            .host
            .current_file_authority_context_for_space(&request.space_id)?;
        self.files.ensure_file_action_permitted(
            &request.file_id,
            FileAction::ShareLink,
            &context,
        )?;
        if self
            .files
            .file_tree_projection(&request.space_id)?
            .nodes
            .iter()
            .any(|node| node.trashed && node.file_id.as_deref() == Some(request.file_id.as_str()))
        {
            return Err(refused(FileShareLinkRefusal::FileInTrash));
        }
        let manifest = self
            .files
            .load_file_manifest_row(&request.file_id)?
            .filter(|manifest| manifest.space_id == request.space_id)
            .ok_or(FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_FILE_MISSING,
            ))?;
        let content_key = self
            .files
            .load_file_content_key(&manifest.file_id, &manifest.revision_id)?
            .ok_or(refused(FileShareLinkRefusal::KeysUnavailable))?;
        let facts = serde_json::from_str::<FileContentFactsV1>(&manifest.content_facts_json)
            .map_err(|serde_json::Error { .. }| refused(FileShareLinkRefusal::ViewNotOffered))?;
        let preview_uploaded = manifest.preview_relay_object_id.is_some();
        let mode = match request.access {
            FileShareAccess::Download => ShareLinkMode::Download,
            FileShareAccess::View => match share_view(
                &facts,
                preview_uploaded,
                manifest.declared_media_type.as_deref(),
                manifest.extension_hint.as_deref().unwrap_or_default(),
                manifest.plaintext_size_bytes,
            ) {
                Some(ShareView::Preview) => ShareLinkMode::PreviewView,
                Some(ShareView::Original) => ShareLinkMode::View,
                None if manifest.preview.is_some() && !preview_uploaded => {
                    return Err(refused(FileShareLinkRefusal::PreviewStillUploading))
                }
                None => return Err(refused(FileShareLinkRefusal::ViewNotOffered)),
            },
        };
        let preview = manifest
            .preview
            .as_ref()
            .filter(|_| preview_uploaded)
            .and_then(|preview| {
                manifest
                    .relay_revision_address(facets_store::FileRevisionRendition::Preview)
                    .map(|(file_id, file_revision_id)| {
                        (
                            preview.plaintext_size_bytes,
                            FileSharePreview {
                                file_id: file_id.to_owned(),
                                file_revision_id: file_revision_id.to_owned(),
                            },
                        )
                    })
            });
        let link =
            ShareLinkAddress::generate(request.password.is_some()).map_err(keys_unavailable)?;
        let keys = link
            .keys(request.password.as_deref().map(String::as_str))
            .map_err(keys_unavailable)?;
        let sealed = keys
            .seal(&SharePayload {
                mode,
                display_name: manifest.display_name.clone(),
                media_type: manifest.declared_media_type.clone().unwrap_or_default(),
                scope_id: manifest.scope_id.as_str().to_owned(),
                revision_id: manifest.revision_id.clone(),
                original_plaintext_size_bytes: manifest.plaintext_size_bytes,
                original_frame_count: manifest.encryption_frame_count,
                preview_plaintext_size_bytes: preview.as_ref().map(|(size, _)| *size),
                key: match mode {
                    ShareLinkMode::PreviewView => content_key.derive_preview_key(),
                    ShareLinkMode::View | ShareLinkMode::Download => content_key,
                },
            })
            .map_err(keys_unavailable)?;
        let share_id = link.share_id().to_text();
        let create = CreateFileShareRequest {
            client_mutation_id: facets_crypto::generate_prefixed_id("share"),
            share_id: share_id.clone(),
            scope_id: manifest.scope_id.clone(),
            file_id: manifest.file_id.clone(),
            file_revision_id: manifest.revision_id.clone(),
            preview: preview.map(|(_, preview)| preview),
            mode,
            has_password: link.has_password(),
            expires_in_days: request.expires_in_days,
            auth_verifier: URL_SAFE_NO_PAD.encode(keys.auth().verifier()),
            sealed_payload: URL_SAFE_NO_PAD.encode(sealed),
        };
        let create_request_json = serde_json::to_string(&create)
            .map_err(|serde_json::Error { .. }| refused(FileShareLinkRefusal::KeysUnavailable))?;
        self.files
            .store
            .files_store_handle_lock()?
            .record_file_share_link(NewFileShareLink {
                share_id: share_id.clone(),
                space_id: request.space_id.as_str().to_owned(),
                scope_id: manifest.scope_id.as_str().to_owned(),
                file_id: manifest.file_id.clone(),
                link_secret: Zeroizing::new(link.secret_bytes().to_vec()),
                has_password: link.has_password(),
                create_request_json,
                retry_after_unix_ms: file_share_clock()?.saturating_add(FILE_SHARE_CREATE_RETRY_MS),
            })?;
        let sent = self
            .file_share_client()
            .and_then(|client| self.send_file_share_create(&client, &create));
        if let Err(error) = &sent {
            self.files
                .store
                .files_store_handle_lock()?
                .settle_file_share_create(&share_id, None)?;
            if !refused_for_good(error) {
                self.enqueue_file_share_revocation(
                    &manifest.scope_id,
                    FileShareRevocationTarget::Share(share_id.clone()),
                )?;
            }
        }
        let expires_at_epoch_seconds = sent?;
        Ok(CreatedFileShareLink {
            share_id,
            url: link.to_url(),
            expires_at_epoch_seconds,
        })
    }

    pub fn list_file_share_links(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Vec<FileShareLinkSummary>, FilesRuntimeError> {
        self.require_remote_file_authority()?;
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        let scope_id = context.grant().scope_id.clone();
        let revokes_any = context.can_revoke_any_share_link();
        let listed = self
            .file_share_client()?
            .list_file_shares(&ListFileSharesRequest {
                scope_id: scope_id.clone(),
                file_id: file_id.to_owned(),
            })?;
        let mut store = self.files.store.files_store_handle_lock()?;
        let on_this_device = store.list_file_share_link_ids(file_id)?;
        let revoking = store.list_file_share_revocation_targets(scope_id.as_str())?;
        Ok(listed
            .shares
            .into_iter()
            .map(|share| FileShareLinkSummary {
                access: match share.mode {
                    ShareLinkMode::PreviewView | ShareLinkMode::View => FileShareAccess::View,
                    ShareLinkMode::Download => FileShareAccess::Download,
                },
                has_password: share.has_password,
                expires_at_epoch_seconds: share.expires_at_epoch_seconds,
                made_by_caller: share.made_by_caller,
                can_copy: on_this_device.contains(&share.share_id),
                can_revoke: share.made_by_caller || revokes_any,
                revoking: revoking.iter().any(|target| match target {
                    FileShareRevocationTarget::Share(share_id) => *share_id == share.share_id,
                    FileShareRevocationTarget::File(revoked_file_id) => revoked_file_id == file_id,
                }),
                share_id: share.share_id,
            })
            .collect())
    }

    pub fn copy_file_share_link(
        &self,
        share_id: &str,
    ) -> Result<Zeroizing<String>, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let stored = self
            .files
            .store
            .files_store_handle_lock()?
            .load_file_share_link_secret(share_id)?
            .filter(|stored| stored.confirmed)
            .ok_or(refused(FileShareLinkRefusal::NotMadeOnThisDevice))?;
        Ok(
            ShareLinkAddress::from_stored(share_id, &stored.link_secret, stored.has_password)
                .map_err(keys_unavailable)?
                .to_url(),
        )
    }

    pub fn revoke_file_share_link(
        &self,
        space_id: &facets_sync::SpaceId,
        share_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        self.enqueue_file_share_revocation(
            &context.grant().scope_id,
            FileShareRevocationTarget::Share(share_id.to_owned()),
        )
    }

    pub(in crate::files) fn enqueue_file_share_revocation(
        &self,
        scope_id: &facets_sync::ScopeId,
        target: FileShareRevocationTarget,
    ) -> Result<(), FilesRuntimeError> {
        self.files
            .store
            .files_store_handle_lock()?
            .enqueue_file_share_revocation(
                &facets_crypto::generate_prefixed_id("share-revoke"),
                scope_id.as_str(),
                &target,
            )
            .map_err(FilesRuntimeError::from)
    }

    pub(in crate::files) fn drain_file_share_work(
        &self,
        client: Option<&ObjectBrokerClient>,
        now_unix_ms: u64,
    ) -> Result<(), FilesRuntimeError> {
        let due = {
            let mut store = self.files.store.files_store_handle_lock()?;
            store.forget_expired_made_share_links(
                i64::try_from(now_unix_ms / 1000).unwrap_or(i64::MAX),
            )?;
            store.list_due_file_share_work(now_unix_ms)?
        };
        for work in due {
            let Some(client) = client else {
                self.settle_file_share_attempt(
                    &work,
                    &FilesRuntimeError::MissingRelayConfig,
                    now_unix_ms,
                )?;
                continue;
            };
            let attempt = match &work {
                FileShareWork::Create {
                    create_request_json,
                    ..
                } => serde_json::from_str::<CreateFileShareRequest>(create_request_json)
                    .map_err(|serde_json::Error { .. }| {
                        refused(FileShareLinkRefusal::KeysUnavailable)
                    })
                    .and_then(|create| self.send_file_share_create(client, &create))
                    .map(|_expires_at| ()),
                FileShareWork::Revoke {
                    client_mutation_id,
                    scope_id,
                    target,
                    ..
                } => self.attempt_file_share_revocation(
                    client,
                    client_mutation_id,
                    scope_id,
                    target,
                    &work,
                ),
            };
            if let Err(error) = attempt {
                self.settle_file_share_attempt(&work, &error, now_unix_ms)?;
                super::report_files_failure(
                    self,
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error.gate_failure(),
                );
            }
        }
        Ok(())
    }

    fn attempt_file_share_revocation(
        &self,
        client: &ObjectBrokerClient,
        client_mutation_id: &str,
        scope_id: &str,
        target: &FileShareRevocationTarget,
        work: &FileShareWork,
    ) -> Result<(), FilesRuntimeError> {
        let scope_id = facets_sync::ScopeId::from(scope_id);
        let sent = match target {
            FileShareRevocationTarget::Share(share_id) => {
                client.revoke_file_share(&RevokeFileShareRequest {
                    client_mutation_id: client_mutation_id.to_owned(),
                    scope_id,
                    share_id: share_id.clone(),
                })
            }
            FileShareRevocationTarget::File(file_id) => {
                client.revoke_file_shares(&RevokeFileSharesRequest {
                    client_mutation_id: client_mutation_id.to_owned(),
                    scope_id,
                    file_id: file_id.clone(),
                })
            }
        };
        sent?;
        self.files
            .store
            .files_store_handle_lock()?
            .settle_file_share_work(work, None)
            .map_err(FilesRuntimeError::from)
    }

    fn send_file_share_create(
        &self,
        client: &ObjectBrokerClient,
        create: &CreateFileShareRequest,
    ) -> Result<i64, FilesRuntimeError> {
        let created = client.create_file_share(create)?;
        self.files
            .store
            .files_store_handle_lock()?
            .settle_file_share_create(&create.share_id, Some(created.expires_at_epoch_seconds))?;
        Ok(created.expires_at_epoch_seconds)
    }

    fn settle_file_share_attempt(
        &self,
        work: &FileShareWork,
        error: &FilesRuntimeError,
        now_unix_ms: u64,
    ) -> Result<(), FilesRuntimeError> {
        let retry_count = match work {
            FileShareWork::Create { retry_count, .. }
            | FileShareWork::Revoke { retry_count, .. } => *retry_count,
        };
        let next_attempt = match error {
            error if refused_for_good(error) => None,
            error => settle_revision_delete_attempt(error, retry_count, now_unix_ms),
        };
        self.files
            .store
            .files_store_handle_lock()?
            .settle_file_share_work(work, next_attempt)
            .map_err(FilesRuntimeError::from)
    }

    fn file_share_client(&self) -> Result<ObjectBrokerClient, FilesRuntimeError> {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(|error| {
                super::super::files_runtime_error_from_cloud_relay_config_error(
                    error,
                    &self.files.store,
                    crate::RuntimeDiagnosticErrorClass::FILE_SHARE_LINK_RELAY_CONFIG_UNAVAILABLE,
                )
            })?;
        ObjectBrokerClient::new(configured.relay_config)
    }
}

fn file_share_clock() -> Result<u64, FilesRuntimeError> {
    super::super::broker_client::upload_clock_now_unix_ms()
}
