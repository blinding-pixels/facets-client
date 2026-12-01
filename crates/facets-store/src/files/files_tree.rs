use crate::validation::required_text_is_invalid;
use std::fmt;

use crate::{validate_file_id, validate_space_id, NewOpaqueUpdate, NewSyncOutboxItem, StoreError};
use serde::{Deserialize, Serialize};

pub const FILE_TREE_OPERATION_ORIGIN: &str = "files-tree-operation";
pub const FILE_PERMANENT_DELETE_TOMBSTONE_REASON: &str = "user-permanent-delete";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTreeNodeKind {
    SpaceRoot,
    Folder,
    File,
    Trash,
}

impl FileTreeNodeKind {
    pub fn as_storage_str(self) -> &'static str {
        match self {
            Self::SpaceRoot => "space_root",
            Self::Folder => "folder",
            Self::File => "file",
            Self::Trash => "trash",
        }
    }

    pub fn from_storage_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "space_root" => Ok(Self::SpaceRoot),
            "folder" => Ok(Self::Folder),
            "file" => Ok(Self::File),
            "trash" => Ok(Self::Trash),
            _ => Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTreeAdmissionStatus {
    Local,
    Received,
    Migrated,
}

impl FileTreeAdmissionStatus {
    pub(crate) fn as_storage_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Received => "received",
            Self::Migrated => "migrated",
        }
    }

    pub(crate) fn from_storage_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "local" => Ok(Self::Local),
            "received" => Ok(Self::Received),
            "migrated" => Ok(Self::Migrated),
            _ => Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFileTreeOperation {
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub operation_id: String,
    pub actor_id: String,
    pub local_order: Option<u64>,
    pub relay_sequence: Option<u64>,
    pub authority_generation: u64,
    pub admission_status: FileTreeAdmissionStatus,
    pub parent_node_id: String,
    pub child_node_id: String,
    pub metadata_kind: FileTreeNodeKind,
    pub metadata_display_name: String,
    pub metadata_sibling_order_key: String,
    pub metadata_bytes: Vec<u8>,
    pub author_signature: Option<Vec<u8>>,
    pub envelope_sequence: Option<u64>,
}

impl fmt::Debug for NewFileTreeOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewFileTreeOperation")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("operation_id", &self.operation_id)
            .field("actor_id", &self.actor_id)
            .field("local_order", &self.local_order)
            .field("relay_sequence", &self.relay_sequence)
            .field("authority_generation", &self.authority_generation)
            .field("admission_status", &self.admission_status)
            .field("parent_node_id", &self.parent_node_id)
            .field("child_node_id", &self.child_node_id)
            .field("metadata_kind", &self.metadata_kind)
            .field(
                "metadata_display_name",
                &redact_text(&self.metadata_display_name),
            )
            .field(
                "metadata_sibling_order_key",
                &self.metadata_sibling_order_key,
            )
            .field("metadata_bytes", &redact_bytes(&self.metadata_bytes))
            .field(
                "author_signature",
                &self.author_signature.as_deref().map(redact_bytes),
            )
            .field("envelope_sequence", &self.envelope_sequence)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredFileTreeOperation {
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub operation_id: String,
    pub actor_id: String,
    pub local_order: Option<u64>,
    pub relay_sequence: Option<u64>,
    pub authority_generation: u64,
    pub admission_status: FileTreeAdmissionStatus,
    pub admitted_at_unix_ms: u64,
    pub parent_node_id: String,
    pub child_node_id: String,
    pub metadata_kind: FileTreeNodeKind,
    pub metadata_display_name: String,
    pub metadata_sibling_order_key: String,
    pub metadata_bytes: Vec<u8>,
    pub author_signature: Option<Vec<u8>>,
    pub envelope_sequence: Option<u64>,
    pub applied_at_unix_ms: u64,
}

impl StoredFileTreeOperation {
    pub fn matches(&self, operation: &NewFileTreeOperation) -> bool {
        self.space_id == operation.space_id
            && self.stream_id == operation.stream_id
            && self.operation_id == operation.operation_id
            && self.actor_id == operation.actor_id
            && self.relay_sequence == operation.relay_sequence
            && self.authority_generation == operation.authority_generation
            && self.parent_node_id == operation.parent_node_id
            && self.child_node_id == operation.child_node_id
            && self.metadata_kind == operation.metadata_kind
            && self.metadata_display_name == operation.metadata_display_name
            && self.metadata_sibling_order_key == operation.metadata_sibling_order_key
            && self.metadata_bytes == operation.metadata_bytes
    }
}

impl fmt::Debug for StoredFileTreeOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredFileTreeOperation")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("operation_id", &self.operation_id)
            .field("actor_id", &self.actor_id)
            .field("local_order", &self.local_order)
            .field("relay_sequence", &self.relay_sequence)
            .field("authority_generation", &self.authority_generation)
            .field("admission_status", &self.admission_status)
            .field("admitted_at_unix_ms", &self.admitted_at_unix_ms)
            .field("parent_node_id", &self.parent_node_id)
            .field("child_node_id", &self.child_node_id)
            .field("metadata_kind", &self.metadata_kind)
            .field(
                "metadata_display_name",
                &redact_text(&self.metadata_display_name),
            )
            .field(
                "metadata_sibling_order_key",
                &self.metadata_sibling_order_key,
            )
            .field("metadata_bytes", &redact_bytes(&self.metadata_bytes))
            .field(
                "author_signature",
                &self.author_signature.as_deref().map(redact_bytes),
            )
            .field("envelope_sequence", &self.envelope_sequence)
            .field("applied_at_unix_ms", &self.applied_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFileTreeSnapshot {
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub relay_sequence: u64,
    pub confirmed_state: Vec<u8>,
}

impl fmt::Debug for NewFileTreeSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewFileTreeSnapshot")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("relay_sequence", &self.relay_sequence)
            .field("confirmed_state", &redact_bytes(&self.confirmed_state))
            .finish()
    }
}

pub struct FileTreeProjectionSource {
    pub operations: Vec<StoredFileTreeOperation>,
    pub confirmed: Option<StoredFileTreeSnapshot>,
    pub operations_revision: i64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredFileTreeSnapshot {
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub relay_sequence: u64,
    pub confirmed_state: Vec<u8>,
    pub created_at_unix_ms: u64,
}

impl fmt::Debug for StoredFileTreeSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredFileTreeSnapshot")
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("relay_sequence", &self.relay_sequence)
            .field("confirmed_state", &redact_bytes(&self.confirmed_state))
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileTreeNode {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub parent_node_id: Option<String>,
    pub node_kind: FileTreeNodeKind,
    pub file_id: Option<String>,
    pub legacy_folder_id: Option<String>,
    pub display_name: String,
    pub sibling_order_key: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileTreeNode {
    pub space_id: facets_sync::SpaceId,
    pub node_id: String,
    pub parent_node_id: Option<String>,
    pub node_kind: FileTreeNodeKind,
    pub file_id: Option<String>,
    pub legacy_folder_id: Option<String>,
    pub display_name: String,
    pub sibling_order_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFileTreeFileNodeMapping {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub node_id: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileTreeFileNodeMapping {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub node_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewFileTreeObjectBinding {
    pub operation: NewFileTreeOperation,
    pub sync_publish: (NewOpaqueUpdate, NewSyncOutboxItem, FileTreeWriteBasis),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileTreeWriteBasis {
    pub head: u64,
    pub accepted_epoch: Option<u64>,
}

pub enum FileTreeCommit<T> {
    Committed(T),
    BasisMoved,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FileTreeOperationReseal {
    pub space_id: facets_sync::SpaceId,
    pub operation_id: String,
    pub expected_update_bytes: Vec<u8>,
    pub rebound_update_bytes: Vec<u8>,
    pub rebound_author_signature: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpublishedPermanentFileDeleteDiscard {
    pub scope_id: facets_sync::ScopeId,
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub operation_id: Option<String>,
    pub tombstone_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FileTreeOperationSyncPublishCancellation {
    pub outbox_id: u64,
    pub claim_owner_id: String,
    pub scope_id: facets_sync::ScopeId,
    pub space_id: facets_sync::SpaceId,
    pub stream_id: String,
    pub operation_id: String,
    pub local_update_sequence: u64,
    pub expected_authority_generation: u64,
    pub decided_at_epoch: u64,
    pub expected_update_bytes: Vec<u8>,
}

impl fmt::Debug for FileTreeOperationSyncPublishCancellation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FileTreeOperationSyncPublishCancellation")
            .field("outbox_id", &self.outbox_id)
            .field("claim_owner_id", &"redacted")
            .field("scope_id", &self.scope_id)
            .field("space_id", &self.space_id)
            .field("stream_id", &self.stream_id)
            .field("operation_id", &"redacted")
            .field("local_update_sequence", &self.local_update_sequence)
            .field(
                "expected_authority_generation",
                &self.expected_authority_generation,
            )
            .field("decided_at_epoch", &self.decided_at_epoch)
            .field("expected_update_bytes", &"redacted")
            .finish()
    }
}

impl fmt::Debug for FileTreeOperationReseal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FileTreeOperationReseal")
            .field("space_id", &self.space_id)
            .field("operation_id", &"redacted")
            .field("expected_update_bytes", &"redacted")
            .field("rebound_update_bytes", &"redacted")
            .field("rebound_author_signature", &"redacted")
            .finish()
    }
}

pub struct NewFileTreeBaselineAdoption {
    pub settlement: crate::JoinBundleEntrySettlement,
    pub snapshot: Option<NewFileTreeSnapshot>,
    pub join_relay_sequence: u64,
    pub operations: Vec<NewFileTreeOperation>,
    pub files_index: Vec<crate::NewRemoteFilesIndexProjection>,
    pub content_keys: Vec<crate::NewFileContentKey>,
    pub permanently_deleted_file_ids: Vec<String>,
    pub projected_nodes: Vec<NewFileTreeNode>,
    pub file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
    pub retained_node_ids: Vec<String>,
}

pub(crate) fn validate_new_file_tree_node(node: &NewFileTreeNode) -> Result<(), StoreError> {
    validate_space_id(&node.space_id)?;
    validate_required("node_id", &node.node_id)?;
    validate_required("display_name", &node.display_name)?;
    validate_required("sibling_order_key", &node.sibling_order_key)?;
    if node
        .parent_node_id
        .as_deref()
        .is_some_and(required_text_is_invalid)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if node.parent_node_id.as_deref() == Some(node.node_id.as_str()) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if node
        .legacy_folder_id
        .as_deref()
        .is_some_and(required_text_is_invalid)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match node.node_kind {
        FileTreeNodeKind::SpaceRoot => {
            if node.parent_node_id.is_some() || node.file_id.is_some() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
        FileTreeNodeKind::Folder => {
            if node.parent_node_id.is_none() || node.file_id.is_some() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
        FileTreeNodeKind::File => {
            let Some(file_id) = node.file_id.as_deref() else {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            };
            validate_file_id(file_id)?;
            if node.parent_node_id.is_none() || node.legacy_folder_id.is_some() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
        FileTreeNodeKind::Trash => {
            if node.parent_node_id.is_some()
                || node.file_id.is_some()
                || node.legacy_folder_id.is_some()
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_new_file_tree_file_node_mapping(
    mapping: &NewFileTreeFileNodeMapping,
) -> Result<(), StoreError> {
    validate_space_id(&mapping.space_id)?;
    validate_file_id(&mapping.file_id)?;
    validate_required("node_id", &mapping.node_id)
}

fn validate_required(_field: &str, value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn redact_text(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        "<redacted>".to_string()
    }
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{}>", value.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_tree_debug_redacts_display_name_and_payload_bytes() {
        let operation = NewFileTreeOperation {
            space_id: "space-1".into(),
            stream_id: "stream-1".to_string(),
            operation_id: "op-1".to_string(),
            actor_id: "actor-1".to_string(),
            local_order: Some(3),
            relay_sequence: None,
            authority_generation: 2,
            admission_status: FileTreeAdmissionStatus::Local,
            parent_node_id: "parent-1".to_string(),
            child_node_id: "child-1".to_string(),
            metadata_kind: FileTreeNodeKind::File,
            metadata_display_name: "sentinel-divorce-papers.pdf".to_string(),
            metadata_sibling_order_key: "order-1".to_string(),
            metadata_bytes: b"sentinel-metadata-plaintext".to_vec(),
            author_signature: Some(b"signature-1".to_vec()),
            envelope_sequence: Some(7),
        };
        let debug = format!("{operation:?}");
        assert!(!debug.contains("sentinel-divorce-papers"));
        assert!(!debug.contains("sentinel-metadata-plaintext"));
        assert!(debug.contains("<redacted>"));
        assert!(debug.contains("space-1"));

        let snapshot = NewFileTreeSnapshot {
            space_id: "space-1".into(),
            stream_id: "stream-1".to_string(),
            relay_sequence: 1,
            confirmed_state: b"sentinel-kernel-state".to_vec(),
        };
        let debug = format!("{snapshot:?}");
        assert!(!debug.contains("sentinel-kernel-state"));
        assert!(debug.contains("<redacted:21>"));
    }
}
