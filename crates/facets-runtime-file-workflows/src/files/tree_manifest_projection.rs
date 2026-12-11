use std::collections::{BTreeMap, BTreeSet};

use facets_store::{
    FileTreeNodeKind, NewFileManifestRow, NewFileTreeOperation, NewRemoteFilesIndexProjection,
    StoreError, StoredFileTreeOperation, StoredSyncAuthorityState, SyncParticipantAuthority,
    SyncStreamAuthorityState,
};
use serde::{Deserialize, Serialize};

use crate::{FilesRuntime, FilesRuntimeError};

const FILE_TREE_METADATA_SCHEMA_VERSION: u64 = 1;
const FILE_TREE_PERMANENT_DELETE_SCHEMA_VERSION: u64 = 2;
const FILE_TREE_METADATA_MAX_BYTES: usize = facets_sync::MAX_MLS_APPLICATION_PAYLOAD_BYTES;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FilesIndexEntryV1 {
    pub file_id: String,
    pub revision_id: String,
    pub uploader_account_id: String,
    pub key_commitment: String,
    pub ciphertext_sha256: String,
    pub revision_object_id: Option<String>,
    pub preview_object_id: Option<String>,
    pub source_project_id: Option<String>,
    pub origin_project_id: Option<String>,
    pub declared_media_type: Option<String>,
    pub extension_hint: Option<String>,
    pub plaintext_size_bytes: u64,
    pub manifest_generation: u64,
    pub project_ids: Vec<String>,
    pub content: ReceivedFileContentFacts,
    pub preview: Option<FilePreviewV1>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct ReceivedFileContentFacts(Box<serde_json::value::RawValue>);

impl ReceivedFileContentFacts {
    pub(crate) fn from_facts(facts: FileContentFactsV1) -> Result<Self, FilesRuntimeError> {
        serde_json::value::to_raw_value(&facts)
            .map(Self)
            .map_err(|_| invalid_tree_metadata())
    }

    pub(crate) fn from_stored_json(json: &str) -> Result<Self, FilesRuntimeError> {
        serde_json::value::RawValue::from_string(json.to_string())
            .map(Self)
            .map_err(|_| invalid_tree_metadata())
    }

    pub(crate) fn as_json(&self) -> &str {
        self.0.get()
    }
}

impl PartialEq for ReceivedFileContentFacts {
    fn eq(&self, other: &Self) -> bool {
        self.0.get() == other.0.get()
    }
}

impl Eq for ReceivedFileContentFacts {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum FileContentFactsV1 {
    Image {
        format: ImageFormatV1,
        pixel_width: u32,
        pixel_height: u32,
    },
    Pdf {
        page_count: Option<u32>,
    },
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ImageFormatV1 {
    Jpeg,
    Png,
    WebP,
    Gif,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FilePreviewV1 {
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub plaintext_size_bytes: u64,
    pub ciphertext_sha256: String,
    pub relay_file_id: String,
    pub relay_revision_id: String,
}

impl FilePreviewV1 {
    fn from_facts(facts: &facets_store::FilePreviewFacts) -> Self {
        Self {
            pixel_width: facts.pixel_width,
            pixel_height: facts.pixel_height,
            plaintext_size_bytes: facts.plaintext_size_bytes,
            ciphertext_sha256: facts.ciphertext_sha256.clone(),
            relay_file_id: facts.relay_file_id.clone(),
            relay_revision_id: facts.relay_revision_id.clone(),
        }
    }

    fn facts(&self) -> facets_store::FilePreviewFacts {
        facets_store::FilePreviewFacts {
            pixel_width: self.pixel_width,
            pixel_height: self.pixel_height,
            plaintext_size_bytes: self.plaintext_size_bytes,
            ciphertext_sha256: self.ciphertext_sha256.clone(),
            relay_file_id: self.relay_file_id.clone(),
            relay_revision_id: self.relay_revision_id.clone(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RuntimeTreeMetadataV1 {
    schema_version: u64,
    kind: FileTreeNodeKind,
    display_name: String,
    sibling_order_key: String,
    file_index: Option<FilesIndexEntryV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    permanent_delete: Option<PermanentFileDeleteProjectionV2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<FilesFolderLinkV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FilesFolderLinkV1 {
    Project {
        project_id: String,
    },
    Document {
        project_id: String,
        document_id: String,
    },
}

impl FilesFolderLinkV1 {
    pub fn node_id(&self, space_id: &facets_sync::SpaceId) -> String {
        super::tree::linked_folder_node_id(space_id, self)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PermanentFileDeleteProjectionV2 {
    file_id: String,
    revision_id: String,
}

#[derive(Clone)]
pub(crate) struct ReceivedPermanentFileDeleteProjection {
    pub plaintext_size_bytes: u64,
    pub manifest_generation: u64,
    pub file_id: String,
    pub revision_id: String,
    pub revision_object_id: Option<String>,
    pub preview_object_id: Option<String>,
    pub preview_relay_address: Option<(String, String)>,
    pub deleted_by_device_id: Option<String>,
}

#[derive(Clone)]
pub(crate) struct CollectedFilesIndexProjections {
    pub active: Vec<NewRemoteFilesIndexProjection>,
    pub permanently_deleted: Vec<ReceivedPermanentFileDeleteProjection>,
    pub excluded_operation_ids: BTreeSet<String>,
}

pub(crate) fn build_files_index_entry(
    runtime: &FilesRuntime,
    file_id: &str,
) -> Result<FilesIndexEntryV1, FilesRuntimeError> {
    let mut store = runtime.store.files_store_handle_lock()?;
    let manifest = store.load_file_manifest_row(file_id)?.ok_or({
        FilesRuntimeError::MissingFileMetadata(
            crate::RuntimeDiagnosticErrorClass::FILES_METADATA_BUILD_FILES_INDEX_ENTRY_1,
        )
    })?;
    let mut project_ids = store
        .list_file_project_associations(file_id)?
        .into_iter()
        .map(|association| association.project_id)
        .collect::<Vec<_>>();
    project_ids.sort();
    project_ids.dedup();

    Ok(FilesIndexEntryV1 {
        file_id: manifest.file_id,
        revision_id: manifest.revision_id,
        uploader_account_id: manifest.delete_authority_account_id,
        key_commitment: manifest.key_commitment,
        ciphertext_sha256: manifest.ciphertext_sha256,
        revision_object_id: manifest.revision_object_id,
        preview_object_id: manifest.preview_relay_object_id,
        source_project_id: manifest.source_project_id,
        origin_project_id: manifest.origin_project_id,
        declared_media_type: manifest.declared_media_type,
        extension_hint: manifest.extension_hint,
        plaintext_size_bytes: manifest.plaintext_size_bytes,
        manifest_generation: manifest.manifest_generation,
        project_ids,
        content: ReceivedFileContentFacts::from_stored_json(&manifest.content_facts_json)?,
        preview: manifest.preview.as_ref().map(FilePreviewV1::from_facts),
    })
}

pub(crate) fn ensure_current_files_index_entry(
    runtime: &FilesRuntime,
    file_id: &str,
    projection: &FilesIndexEntryV1,
) -> Result<(), FilesRuntimeError> {
    if build_files_index_entry(runtime, file_id)? != *projection {
        return Err(invalid_tree_metadata());
    }
    Ok(())
}

pub(crate) fn encode_runtime_tree_metadata(
    kind: FileTreeNodeKind,
    display_name: &str,
    sibling_order_key: &str,
    file_index: Option<FilesIndexEntryV1>,
) -> Result<Vec<u8>, FilesRuntimeError> {
    if (kind == FileTreeNodeKind::File) != file_index.is_some() {
        return Err(invalid_tree_metadata());
    }
    let bytes = serde_json::to_vec(&RuntimeTreeMetadataV1 {
        schema_version: FILE_TREE_METADATA_SCHEMA_VERSION,
        kind,
        display_name: display_name.to_string(),
        sibling_order_key: sibling_order_key.to_string(),
        file_index,
        permanent_delete: None,
        link: None,
    })
    .map_err(|_| invalid_tree_metadata())?;
    if bytes.is_empty() || bytes.len() > FILE_TREE_METADATA_MAX_BYTES {
        return Err(invalid_tree_metadata());
    }
    Ok(bytes)
}

pub(crate) fn encode_runtime_tree_linked_folder_metadata(
    display_name: &str,
    sibling_order_key: &str,
    link: FilesFolderLinkV1,
) -> Result<Vec<u8>, FilesRuntimeError> {
    let bytes = serde_json::to_vec(&RuntimeTreeMetadataV1 {
        schema_version: FILE_TREE_METADATA_SCHEMA_VERSION,
        kind: FileTreeNodeKind::Folder,
        display_name: display_name.to_string(),
        sibling_order_key: sibling_order_key.to_string(),
        file_index: None,
        permanent_delete: None,
        link: Some(link),
    })
    .map_err(|_| invalid_tree_metadata())?;
    if bytes.is_empty() || bytes.len() > FILE_TREE_METADATA_MAX_BYTES {
        return Err(invalid_tree_metadata());
    }
    Ok(bytes)
}

pub(crate) fn file_tree_folder_link(
    space_id: &facets_sync::SpaceId,
    kind: FileTreeNodeKind,
    child_node_id: &str,
    metadata_bytes: &[u8],
    diagnostics: &super::store::FilesStoreHandle,
) -> Option<FilesFolderLinkV1> {
    if kind != FileTreeNodeKind::Folder {
        return None;
    }
    serde_json::from_slice::<RuntimeTreeMetadataV1>(metadata_bytes)
        .map_or_else(
            |diagnostic_discard_error| {
                diagnostics.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_FOLDER_LINK_JSON,
                    crate::RuntimeDiagnosticErrorClass::files_folder_link_json_diagnostic_class(
                        diagnostic_discard_error.classify(),
                    ),
                );
                None
            },
            Some,
        )?
        .link
        .filter(|link| link.node_id(space_id) == child_node_id)
}

pub(crate) fn encode_runtime_tree_permanent_delete_metadata(
    display_name: &str,
    sibling_order_key: &str,
    file_id: &str,
    revision_id: &str,
) -> Result<Vec<u8>, FilesRuntimeError> {
    if file_id.is_empty() || revision_id.is_empty() {
        return Err(invalid_tree_metadata());
    }
    let bytes = serde_json::to_vec(&RuntimeTreeMetadataV1 {
        schema_version: FILE_TREE_PERMANENT_DELETE_SCHEMA_VERSION,
        kind: FileTreeNodeKind::File,
        display_name: display_name.to_string(),
        sibling_order_key: sibling_order_key.to_string(),
        file_index: None,
        permanent_delete: Some(PermanentFileDeleteProjectionV2 {
            file_id: file_id.to_string(),
            revision_id: revision_id.to_string(),
        }),
        link: None,
    })
    .map_err(|_| invalid_tree_metadata())?;
    if bytes.is_empty() || bytes.len() > FILE_TREE_METADATA_MAX_BYTES {
        return Err(invalid_tree_metadata());
    }
    Ok(bytes)
}

pub(crate) fn operation_has_matching_permanent_delete(
    operation: &StoredFileTreeOperation,
    file_id: &str,
    revision_id: &str,
) -> Result<bool, FilesRuntimeError> {
    let metadata = decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )?;
    Ok(metadata
        .permanent_delete
        .is_some_and(|delete| delete.file_id == file_id && delete.revision_id == revision_id))
}

pub(crate) fn node_creation_witness_operation_ids<'a>(
    operations: &[StoredFileTreeOperation],
    node_ids: impl IntoIterator<Item = &'a str>,
    excluded_operation_ids: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut earliest = BTreeMap::<&str, &StoredFileTreeOperation>::new();
    for operation in operations
        .iter()
        .filter(|operation| !excluded_operation_ids.contains(&operation.operation_id))
    {
        earliest
            .entry(operation.child_node_id.as_str())
            .and_modify(|prior| {
                if operation_order(operation) < operation_order(prior) {
                    *prior = operation;
                }
            })
            .or_insert(operation);
    }
    node_ids
        .into_iter()
        .filter_map(|node_id| earliest.get(node_id))
        .map(|operation| operation.operation_id.clone())
        .collect()
}

pub(crate) fn file_tree_operation_integrity_holds(
    space_id: &facets_sync::SpaceId,
    operation: &NewFileTreeOperation,
) -> bool {
    if facets_store::validate_file_tree_operation(operation).is_err()
        || super::tree::is_file_tree_file_node_id(&operation.child_node_id)
            != (operation.metadata_kind == FileTreeNodeKind::File)
        || super::tree::facets_operation_from_stored(
            &super::tree_baseline_content::stored_file_tree_operation_for_projection(operation),
        )
        .is_err()
    {
        return false;
    }
    let Ok(metadata) = decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    ) else {
        return false;
    };
    if super::tree::is_linked_folder_node_id(&operation.child_node_id) != metadata.link.is_some()
        || metadata
            .link
            .as_ref()
            .is_some_and(|link| link.node_id(space_id) != operation.child_node_id)
    {
        return false;
    }
    let node_file_id = match (&metadata.file_index, &metadata.permanent_delete) {
        (Some(entry), None)
            if entry.hashes_to_its_file_id(space_id)
                && entry
                    .manifest_row(
                        space_id,
                        &facets_sync::ScopeId::for_space(space_id),
                        space_id,
                        &operation.metadata_display_name,
                    )
                    .is_some_and(|row| facets_store::validate_file_manifest_row(&row).is_ok()) =>
        {
            &entry.file_id
        }
        (None, Some(delete)) => &delete.file_id,
        (None, None) => return true,
        _ => return false,
    };
    super::tree::deterministic_file_tree_node_id(space_id, node_file_id) == operation.child_node_id
}

pub(crate) fn file_tree_operation_is_permanent_delete(operation: &StoredFileTreeOperation) -> bool {
    decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )
    .is_ok_and(|metadata| metadata.permanent_delete.is_some())
}

pub(crate) fn permanent_delete_authorized_at_epoch(
    authority: &StoredSyncAuthorityState,
    operation: &StoredFileTreeOperation,
    epoch: u64,
) -> bool {
    let mut rebound = operation.clone();
    rebound.authority_generation = epoch;
    ensure_operation_actor_may_permanently_delete(&authority.authority, &rebound).is_ok()
}

pub(crate) fn validate_file_tree_operation_metadata(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    kind: FileTreeNodeKind,
    display_name: &str,
    sibling_order_key: &str,
    metadata_bytes: &[u8],
) -> Result<(), StoreError> {
    decode_runtime_tree_metadata(kind, display_name, sibling_order_key, metadata_bytes)
        .map(|_| ())
        .map_err(|error| { diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_METADATA_VALIDATE, error.diagnostic_class(), false); StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct } })
}

pub(crate) struct FileTreeOperationKeyCommitment {
    pub file_id: String,
    pub revision_id: String,
    pub key_commitment: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileTreeOperationAuthorVerdict {
    Authorized,
    PermanentDeleteUnauthorized,
    CreateNotUploaderAuthored,
    AuthorNotActiveAtGeneration,
    PublishUnauthorized,
}

pub(crate) fn file_tree_baseline_operation_author_verdict(
    authority: &SyncStreamAuthorityState,
    space_id: &facets_sync::SpaceId,
    operation: &StoredFileTreeOperation,
) -> FileTreeOperationAuthorVerdict {
    let Ok(participant) = participant_for_operation_actor(authority, operation) else {
        return FileTreeOperationAuthorVerdict::AuthorNotActiveAtGeneration;
    };
    if !facets_runtime_foundation::membership_policy::MembershipLifecycle::sync_participant_could_publish_at_epoch(
        participant,
        operation.authority_generation,
    ) {
        return FileTreeOperationAuthorVerdict::PublishUnauthorized;
    }
    file_tree_operation_author_verdict(authority, space_id, operation)
}

pub(crate) fn file_tree_operation_author_verdict(
    authority: &SyncStreamAuthorityState,
    space_id: &facets_sync::SpaceId,
    operation: &StoredFileTreeOperation,
) -> FileTreeOperationAuthorVerdict {
    let Ok(metadata) = decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    ) else {
        return FileTreeOperationAuthorVerdict::Authorized;
    };
    if metadata.permanent_delete.is_some()
        && ensure_operation_actor_may_permanently_delete(authority, operation).is_err()
    {
        return FileTreeOperationAuthorVerdict::PermanentDeleteUnauthorized;
    }
    if let Some(entry) = metadata.file_index {
        if operation.operation_id
            == super::tree::file_create_operation_id(space_id, &entry.file_id, &operation.actor_id)
            && !operation_is_uploader_authored(authority, operation, &entry.uploader_account_id)
        {
            return FileTreeOperationAuthorVerdict::CreateNotUploaderAuthored;
        }
    }
    FileTreeOperationAuthorVerdict::Authorized
}

fn operation_is_uploader_authored(
    authority: &SyncStreamAuthorityState,
    operation: &StoredFileTreeOperation,
    uploader_account_id: &str,
) -> bool {
    account_for_operation_actor(authority, operation)
        .is_ok_and(|account_id| account_id == uploader_account_id)
}

pub(crate) fn file_tree_operation_key_commitment(
    operation: &NewFileTreeOperation,
    diagnostics: &super::store::FilesStoreHandle,
) -> Option<FileTreeOperationKeyCommitment> {
    decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )
    .map_or_else(
        |diagnostic_discard_error| {
            diagnostics.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_KEY_COMMITMENT_METADATA,
                diagnostic_discard_error.diagnostic_class(),
            );
            None
        },
        Some,
    )?
    .file_index
    .map(|entry| FileTreeOperationKeyCommitment {
        file_id: entry.file_id,
        revision_id: entry.revision_id,
        key_commitment: entry.key_commitment,
    })
}

pub(crate) fn file_tree_operation_target_file_id(
    operation: &NewFileTreeOperation,
    diagnostics: &super::store::FilesStoreHandle,
) -> Option<String> {
    let metadata = decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )
    .map_or_else(
        |diagnostic_discard_error| {
            diagnostics.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_TARGET_METADATA,
                diagnostic_discard_error.diagnostic_class(),
            );
            None
        },
        Some,
    )?;
    metadata
        .file_index
        .map(|entry| entry.file_id)
        .or_else(|| metadata.permanent_delete.map(|deletion| deletion.file_id))
}

pub(crate) fn file_tree_operation_manifest_object_binding(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    operation: &NewFileTreeOperation,
) -> Result<Option<(String, String, Option<String>, Option<String>)>, StoreError> {
    let metadata = decode_runtime_tree_metadata(
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )
    .map_err(|error| { diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_METADATA_MANIFEST_BINDING, error.diagnostic_class(), false); StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct } })?;
    Ok(metadata.file_index.map(|manifest| {
        (
            manifest.file_id,
            manifest.revision_id,
            manifest.revision_object_id,
            manifest.preview_object_id,
        )
    }))
}

pub(crate) fn collect_remote_files_index_projections(
    runtime: &FilesRuntime,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    operations: &[StoredFileTreeOperation],
) -> Result<CollectedFilesIndexProjections, FilesRuntimeError> {
    if !operations
        .iter()
        .any(|operation| operation.metadata_kind == FileTreeNodeKind::File)
    {
        return Ok(CollectedFilesIndexProjections {
            active: Vec::new(),
            permanently_deleted: Vec::new(),
            excluded_operation_ids: BTreeSet::new(),
        });
    }
    let (authority, root_folder_id) = {
        let mut store = runtime.store.files_store_handle_lock()?;
        let authority = store
            .load_sync_authority_state(scope_id, stream_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        if authority.authority.space_id != *space_id
            || authority.authority.scope_id != *scope_id
            || authority.authority.stream_id != stream_id
        {
            return Err(invalid_tree_metadata());
        }
        let root = store
            .load_file_root_folder_node_for_space(space_id)?
            .ok_or(StoreError::InvalidFileMaterializationState {
                cause: facets_store::StoreFileMaterializationCause::Direct,
            })?;
        if root.space_id != *space_id || root.parent_folder_id.is_some() {
            return Err(invalid_tree_metadata());
        }
        (authority, root.folder_id)
    };

    let mut operations_by_node = BTreeMap::<&str, Vec<&StoredFileTreeOperation>>::new();
    for operation in operations {
        operations_by_node
            .entry(operation.child_node_id.as_str())
            .or_default()
            .push(operation);
    }

    let mut projections = Vec::new();
    let mut permanently_deleted = Vec::new();
    let mut excluded_operation_ids = BTreeSet::new();
    for (node_id, node_operations) in operations_by_node {
        let node = FoldedFileNode::fold(
            &authority.authority,
            space_id,
            node_id,
            &node_operations,
            &runtime.store,
        );
        excluded_operation_ids.extend(node.excluded.iter().map(|id| id.to_string()));
        let Some(entry) = node.entries.first().map(|valid| &valid.entry) else {
            continue;
        };
        if let Some(deleted_by_device_id) = node.permanently_deleted_by {
            let binding = node.binding.clone().unwrap_or_default();
            permanently_deleted.push(ReceivedPermanentFileDeleteProjection {
                deleted_by_device_id: Some(deleted_by_device_id.to_string()),
                plaintext_size_bytes: entry.plaintext_size_bytes,
                manifest_generation: entry.manifest_generation,
                file_id: entry.file_id.clone(),
                revision_id: entry.revision_id.clone(),
                revision_object_id: binding.revision_object_id,
                preview_object_id: binding.preview_object_id,
                preview_relay_address: entry.preview.as_ref().map(|preview| {
                    (
                        preview.relay_file_id.clone(),
                        preview.relay_revision_id.clone(),
                    )
                }),
            });
            continue;
        }
        let (Some(winner), Some(binding)) = (node.entries.last(), node.binding.clone()) else {
            continue;
        };
        if binding.revision_object_id.is_none() && binding.preview_object_id.is_none() {
            continue;
        }
        if !node.uploader_authored {
            continue;
        }
        let Some(manifest) = winner.entry.manifest_row(
            space_id,
            scope_id,
            &root_folder_id,
            &winner.operation.metadata_display_name,
        ) else {
            continue;
        };
        projections.push(NewRemoteFilesIndexProjection {
            revision_object_id: binding.revision_object_id,
            preview_relay_object_id: binding.preview_object_id,
            manifest,
            project_associations: winner.project_associations.clone(),
        });
    }
    projections.sort_by(|left, right| left.manifest.file_id.cmp(&right.manifest.file_id));
    permanently_deleted.sort_by(|left, right| left.file_id.cmp(&right.file_id));
    Ok(CollectedFilesIndexProjections {
        active: projections,
        permanently_deleted,
        excluded_operation_ids,
    })
}

struct ValidFileEntry<'a> {
    operation: &'a StoredFileTreeOperation,
    entry: FilesIndexEntryV1,
    project_associations: Vec<facets_store::NewFileProjectAssociation>,
}

struct FoldedFileNode<'a> {
    entries: Vec<ValidFileEntry<'a>>,
    excluded: Vec<&'a str>,
    permanently_deleted_by: Option<&'a str>,
    uploader_authored: bool,
    binding: Option<FileObjectBinding>,
}

#[derive(Clone, Default)]
struct FileObjectBinding {
    revision_object_id: Option<String>,
    preview_object_id: Option<String>,
}

impl FileObjectBinding {
    fn merge(mut self, entry: &FilesIndexEntryV1) -> Option<Self> {
        for (bound, object_id) in [
            (&mut self.revision_object_id, &entry.revision_object_id),
            (&mut self.preview_object_id, &entry.preview_object_id),
        ] {
            match (bound.as_ref(), object_id) {
                (Some(bound), Some(object_id)) if bound != object_id => return None,
                (None, Some(object_id)) => *bound = Some(object_id.clone()),
                _ => {}
            }
        }
        Some(self)
    }
}

impl<'a> FoldedFileNode<'a> {
    fn fold(
        authority: &SyncStreamAuthorityState,
        space_id: &facets_sync::SpaceId,
        node_id: &str,
        node_operations: &[&'a StoredFileTreeOperation],
        diagnostics: &super::store::FilesStoreHandle,
    ) -> Self {
        let mut node = Self {
            entries: Vec::new(),
            excluded: Vec::new(),
            permanently_deleted_by: None,
            uploader_authored: false,
            binding: Some(FileObjectBinding::default()),
        };
        if !super::tree::is_file_tree_file_node_id(node_id) {
            return node;
        }
        let mut node_operations = node_operations.to_vec();
        node_operations.sort_by_key(|left| operation_order(left));
        let node_operations = node_operations.as_slice();
        let conflicting = conflicting_crdt_timestamps(node_operations);
        let mut deletions = Vec::new();
        for operation in node_operations {
            let accepted = !conflicting.contains(&operation_order(operation))
                && operation.metadata_kind == FileTreeNodeKind::File
                && match decode_runtime_tree_metadata(
                    operation.metadata_kind,
                    &operation.metadata_display_name,
                    &operation.metadata_sibling_order_key,
                    &operation.metadata_bytes,
                ) {
                    Ok(RuntimeTreeMetadataV1 {
                        file_index: Some(entry),
                        ..
                    }) => Self::valid_entry(
                        authority,
                        space_id,
                        node_id,
                        operation,
                        entry,
                        diagnostics,
                    )
                    .map(|valid| node.entries.push(valid))
                    .is_some(),
                    Ok(RuntimeTreeMetadataV1 {
                        permanent_delete: Some(deletion),
                        ..
                    }) => {
                        (super::tree::deterministic_file_tree_node_id(space_id, &deletion.file_id)
                            == node_id
                            && ensure_operation_actor_may_permanently_delete(authority, operation)
                                .is_ok())
                        .then(|| deletions.push((deletion, operation.actor_id.as_str())))
                        .is_some()
                    }
                    _ => false,
                };
            if !accepted {
                node.excluded.push(operation.operation_id.as_str());
            }
        }
        node.entries.sort_by(|left, right| {
            operation_order(left.operation).cmp(&operation_order(right.operation))
        });
        for valid in &node.entries {
            if operation_is_uploader_authored(
                authority,
                valid.operation,
                &valid.entry.uploader_account_id,
            ) {
                node.uploader_authored = true;
                node.binding = node
                    .binding
                    .take()
                    .and_then(|binding| binding.merge(&valid.entry));
            }
        }
        node.permanently_deleted_by = node.entries.first().and_then(|valid| {
            deletions
                .iter()
                .find(|(deletion, _)| {
                    deletion.file_id == valid.entry.file_id
                        && deletion.revision_id == valid.entry.revision_id
                })
                .map(|(_, actor_id)| *actor_id)
        });
        node
    }

    fn valid_entry(
        authority: &SyncStreamAuthorityState,
        space_id: &facets_sync::SpaceId,
        node_id: &str,
        operation: &'a StoredFileTreeOperation,
        entry: FilesIndexEntryV1,
        diagnostics: &super::store::FilesStoreHandle,
    ) -> Option<ValidFileEntry<'a>> {
        let creates_the_file = operation.operation_id
            == super::tree::file_create_operation_id(space_id, &entry.file_id, &operation.actor_id);
        if !entry.hashes_to_its_file_id(space_id)
            || super::tree::deterministic_file_tree_node_id(space_id, &entry.file_id) != node_id
            || (creates_the_file
                && entry.revision_object_id.is_none()
                && entry.preview_object_id.is_none())
            || entry.preview_object_id.as_deref().is_some_and(|object_id| {
                entry.preview.is_none()
                    || facets_crypto::validate_b2_revision_object_id(object_id).is_err()
            })
        {
            return None;
        }
        let author_account_id = account_for_operation_actor(authority, operation).map_or_else(
            |diagnostic_discard_error| {
                diagnostics.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_ENTRY_AUTHOR,
                    diagnostic_discard_error.diagnostic_class(),
                );
                None
            },
            Some,
        )?;
        let project_associations = super::associations::project_associations_from_tree_manifest(
            space_id,
            &entry,
            &author_account_id,
        )?;
        Some(ValidFileEntry {
            operation,
            entry,
            project_associations,
        })
    }
}

fn conflicting_crdt_timestamps(
    operations: &[&StoredFileTreeOperation],
) -> BTreeSet<super::tree::FileTreeFoldPosition> {
    let mut seen = BTreeMap::<super::tree::FileTreeFoldPosition, &StoredFileTreeOperation>::new();
    let mut conflicting = BTreeSet::new();
    for operation in operations {
        let key = operation_order(operation);
        if let Some(existing) = seen.insert(key, operation) {
            if !same_crdt_operation(existing, operation) {
                conflicting.insert(key);
            }
        }
    }
    conflicting
}

pub(crate) fn confirmed_file_tree_witnesses(
    confirmed_operations: &[StoredFileTreeOperation],
    topology: &facets_files_tree::FacetsTreeBaseline,
    excluded_operation_ids: &BTreeSet<String>,
) -> Result<Vec<StoredFileTreeOperation>, FilesRuntimeError> {
    let mut retained = compact_manifest_witnesses(confirmed_operations, excluded_operation_ids)?
        .into_iter()
        .map(|operation| operation.operation_id)
        .collect::<BTreeSet<_>>();
    retained.extend(node_creation_witness_operation_ids(
        confirmed_operations,
        topology.nodes.iter().map(|node| node.node_id.as_str()),
        excluded_operation_ids,
    ));
    Ok(confirmed_operations
        .iter()
        .filter(|operation| retained.contains(&operation.operation_id))
        .cloned()
        .collect())
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum FoldWitnessKey<'a> {
    UploadBinding {
        actor_id: &'a str,
        uploader_account_id: String,
        file_id: String,
        revision_id: String,
        revision_object_id: Option<String>,
        preview_object_id: Option<String>,
        hashes_to_its_file_id: bool,
    },
    FirstAcceptedEntry,
    AcceptedEntry {
        actor_id: &'a str,
        uploader_account_id: String,
        revision_object_id: Option<String>,
        preview_object_id: Option<String>,
    },
    PermanentDelete {
        actor_id: &'a str,
        file_id: String,
        revision_id: String,
    },
}

pub(crate) fn compact_manifest_witnesses(
    operations: &[StoredFileTreeOperation],
    excluded_operation_ids: &BTreeSet<String>,
) -> Result<Vec<StoredFileTreeOperation>, FilesRuntimeError> {
    let mut by_node = BTreeMap::<&str, Vec<&StoredFileTreeOperation>>::new();
    for operation in operations {
        by_node
            .entry(&operation.child_node_id)
            .or_default()
            .push(operation);
    }
    let mut retained = BTreeMap::new();
    for node_operations in by_node.values() {
        let mut earliest = BTreeMap::<FoldWitnessKey<'_>, &StoredFileTreeOperation>::new();
        let mut latest_entry_by_actor = BTreeMap::<&str, &StoredFileTreeOperation>::new();
        for operation in node_operations.iter().copied() {
            let accepted = !excluded_operation_ids.contains(&operation.operation_id);
            let Ok(metadata) = decode_runtime_tree_metadata(
                operation.metadata_kind,
                &operation.metadata_display_name,
                &operation.metadata_sibling_order_key,
                &operation.metadata_bytes,
            ) else {
                continue;
            };
            if let Some(entry) = metadata.file_index {
                let hashes_to_its_file_id = entry.hashes_to_its_file_id(&operation.space_id);
                if entry.revision_object_id.is_some() || entry.preview_object_id.is_some() {
                    keep_earliest(
                        &mut earliest,
                        FoldWitnessKey::UploadBinding {
                            actor_id: operation.actor_id.as_str(),
                            uploader_account_id: entry.uploader_account_id.clone(),
                            file_id: entry.file_id.clone(),
                            revision_id: entry.revision_id.clone(),
                            revision_object_id: entry.revision_object_id.clone(),
                            preview_object_id: entry.preview_object_id.clone(),
                            hashes_to_its_file_id,
                        },
                        operation,
                    );
                }
                if !accepted {
                    continue;
                }
                if operation.operation_id
                    == super::tree::file_create_operation_id(
                        &operation.space_id,
                        &entry.file_id,
                        &operation.actor_id,
                    )
                {
                    retained.insert(operation_order(operation), operation.clone());
                }
                keep_earliest(&mut earliest, FoldWitnessKey::FirstAcceptedEntry, operation);
                keep_earliest(
                    &mut earliest,
                    FoldWitnessKey::AcceptedEntry {
                        actor_id: operation.actor_id.as_str(),
                        uploader_account_id: entry.uploader_account_id.clone(),
                        revision_object_id: entry.revision_object_id.clone(),
                        preview_object_id: entry.preview_object_id.clone(),
                    },
                    operation,
                );
                if hashes_to_its_file_id {
                    let latest = latest_entry_by_actor
                        .entry(operation.actor_id.as_str())
                        .or_insert(operation);
                    if operation_order(operation) > operation_order(latest) {
                        *latest = operation;
                    }
                }
            } else if accepted {
                if let Some(deletion) = metadata.permanent_delete {
                    keep_earliest(
                        &mut earliest,
                        FoldWitnessKey::PermanentDelete {
                            actor_id: operation.actor_id.as_str(),
                            file_id: deletion.file_id,
                            revision_id: deletion.revision_id,
                        },
                        operation,
                    );
                }
            }
        }
        for witness in latest_entry_by_actor
            .into_values()
            .chain(earliest.into_values())
        {
            retained.insert(operation_order(witness), witness.clone());
        }
        if let Some(winner) = node_operations
            .iter()
            .copied()
            .filter(|operation| !excluded_operation_ids.contains(&operation.operation_id))
            .max_by_key(|operation| operation_order(operation))
        {
            retained.insert(operation_order(winner), winner.clone());
        }
    }
    Ok(retained.into_values().collect())
}

fn keep_earliest<'a>(
    earliest: &mut BTreeMap<FoldWitnessKey<'a>, &'a StoredFileTreeOperation>,
    key: FoldWitnessKey<'a>,
    operation: &'a StoredFileTreeOperation,
) {
    let held = earliest.entry(key).or_insert(operation);
    if operation_order(operation) < operation_order(held) {
        *held = operation;
    }
}

fn decode_runtime_tree_metadata(
    kind: FileTreeNodeKind,
    display_name: &str,
    sibling_order_key: &str,
    metadata_bytes: &[u8],
) -> Result<RuntimeTreeMetadataV1, FilesRuntimeError> {
    if metadata_bytes.is_empty() || metadata_bytes.len() > facets_sync::RELAY_MAX_ENVELOPE_BYTES {
        return Err(invalid_tree_metadata());
    }
    let metadata: RuntimeTreeMetadataV1 =
        serde_json::from_slice(metadata_bytes).map_err(|_| invalid_tree_metadata())?;
    if metadata.kind != kind
        || metadata.display_name != display_name
        || metadata.sibling_order_key != sibling_order_key
    {
        return Err(invalid_tree_metadata());
    }
    let valid = match metadata.schema_version {
        FILE_TREE_METADATA_SCHEMA_VERSION => {
            metadata.permanent_delete.is_none()
                && (kind == FileTreeNodeKind::File) == metadata.file_index.is_some()
                && (metadata.link.is_none() || kind == FileTreeNodeKind::Folder)
        }
        FILE_TREE_PERMANENT_DELETE_SCHEMA_VERSION => {
            metadata.link.is_none()
                && kind == FileTreeNodeKind::File
                && metadata.file_index.is_none()
                && metadata.permanent_delete.is_some()
        }
        _ => false,
    };
    if !valid {
        return Err(invalid_tree_metadata());
    }
    if metadata
        .file_index
        .as_ref()
        .and_then(|entry| entry.revision_object_id.as_deref())
        .is_some_and(|object_id| facets_crypto::validate_b2_revision_object_id(object_id).is_err())
    {
        return Err(invalid_tree_metadata());
    }
    Ok(metadata)
}

fn account_for_operation_actor(
    authority: &SyncStreamAuthorityState,
    operation: &StoredFileTreeOperation,
) -> Result<String, FilesRuntimeError> {
    Ok(participant_for_operation_actor(authority, operation)?
        .account_subject
        .clone())
}

fn ensure_operation_actor_may_permanently_delete(
    authority: &SyncStreamAuthorityState,
    operation: &StoredFileTreeOperation,
) -> Result<(), FilesRuntimeError> {
    let participant = participant_for_operation_actor(authority, operation)?;
    let role = participant
        .role_at_epoch(operation.authority_generation)
        .ok_or_else(invalid_tree_metadata)?;
    if !facets_runtime_foundation::membership_policy::MembershipLifecycle::role_may_permanently_delete_files(role) {
        return Err(invalid_tree_metadata());
    }
    Ok(())
}

fn participant_for_operation_actor<'a>(
    authority: &'a SyncStreamAuthorityState,
    operation: &StoredFileTreeOperation,
) -> Result<&'a SyncParticipantAuthority, FilesRuntimeError> {
    let device = authority
        .devices
        .iter()
        .find(|device| {
            device.device_id == operation.actor_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    operation.authority_generation,
                )
        })
        .ok_or_else(invalid_tree_metadata)?;
    let participant = authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == device.participant_id)
        .ok_or_else(invalid_tree_metadata)?;
    let epoch = operation.authority_generation;
    if epoch == 0
        || !facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
            participant.granted_at_epoch,
            participant.removed_at_epoch,
            epoch,
        )
    {
        return Err(invalid_tree_metadata());
    }
    Ok(participant)
}

fn operation_order(operation: &StoredFileTreeOperation) -> super::tree::FileTreeFoldPosition {
    super::tree::file_tree_operation_fold_position(operation)
}

fn same_crdt_operation(
    existing: &StoredFileTreeOperation,
    operation: &StoredFileTreeOperation,
) -> bool {
    existing.parent_node_id == operation.parent_node_id
        && existing.child_node_id == operation.child_node_id
        && existing.metadata_kind == operation.metadata_kind
        && existing.metadata_display_name == operation.metadata_display_name
        && existing.metadata_sibling_order_key == operation.metadata_sibling_order_key
        && existing.metadata_bytes == operation.metadata_bytes
        && existing.authority_generation == operation.authority_generation
}

impl FilesIndexEntryV1 {
    fn manifest_row(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        parent_folder_id: &str,
        display_name: &str,
    ) -> Option<NewFileManifestRow> {
        Some(NewFileManifestRow {
            file_id: self.file_id.clone(),
            space_id: space_id.clone(),
            source_project_id: self.source_project_id.clone(),
            origin_project_id: self.origin_project_id.clone(),
            parent_folder_id: parent_folder_id.to_string(),
            delete_authority_account_id: self.uploader_account_id.clone(),
            scope_id: scope_id.clone(),
            revision_id: self.revision_id.clone(),
            display_name: display_name.to_string(),
            declared_media_type: self.declared_media_type.clone(),
            extension_hint: self.extension_hint.clone(),
            plaintext_size_bytes: self.plaintext_size_bytes,
            encryption_frame_count: facets_crypto::file_encryption_record_count(
                self.plaintext_size_bytes,
            )?,
            manifest_generation: self.manifest_generation,
            key_commitment: self.key_commitment.clone(),
            ciphertext_sha256: self.ciphertext_sha256.clone(),
            content_facts_json: self.content.as_json().to_string(),
            preview: self.preview.as_ref().map(FilePreviewV1::facts),
        })
    }

    fn hashes_to_its_file_id(&self, space_id: &facets_sync::SpaceId) -> bool {
        self.manifest_generation == 1
            && facets_crypto::Sha256Hex::parse(&self.key_commitment).is_ok()
            && facets_crypto::Sha256Hex::parse(&self.ciphertext_sha256).is_ok()
            && self.preview.as_ref().is_none_or(|preview| {
                preview.pixel_width > 0
                    && preview.pixel_height > 0
                    && preview.plaintext_size_bytes > 0
                    && preview.plaintext_size_bytes
                        <= facets_store::FILE_PREVIEW_MAX_PLAINTEXT_BYTES
                    && facets_crypto::Sha256Hex::parse(&preview.ciphertext_sha256).is_ok()
            })
            && facets_crypto::content_addressed_file_id(&facets_crypto::FileContentIdentity {
                space_id,
                revision_id: &self.revision_id,
                uploader_account_id: &self.uploader_account_id,
                key_commitment_sha256: &self.key_commitment,
                ciphertext_sha256: &self.ciphertext_sha256,
                plaintext_size_bytes: self.plaintext_size_bytes,
                declared_media_type: self.declared_media_type.as_deref(),
                extension_hint: self.extension_hint.as_deref(),
                source_project_id: self.source_project_id.as_deref(),
                origin_project_id: self.origin_project_id.as_deref(),
                content_facts: self.content.as_json().as_bytes(),
                preview: self
                    .preview
                    .as_ref()
                    .map(|preview| facets_crypto::FilePreviewIdentity {
                        pixel_width: preview.pixel_width,
                        pixel_height: preview.pixel_height,
                        plaintext_size_bytes: preview.plaintext_size_bytes,
                        ciphertext_sha256: &preview.ciphertext_sha256,
                    }),
            }) == self.file_id
    }
}

pub(crate) fn invalid_tree_metadata() -> FilesRuntimeError {
    FilesRuntimeError::Store(StoreError::InvalidAuthorityState {
        cause: facets_store::StoreSyncAuthorityCause::Direct,
    })
}
