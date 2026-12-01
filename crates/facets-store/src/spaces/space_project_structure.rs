use crate::{
    DocumentLaneAuthorityView, NewSurfaceBinding, SpaceProjectStructureStore, StoreError,
    StoredSurfaceBinding,
};

pub fn load_host_project_in_space(
    store: &mut (impl SpaceProjectStructureStore + ?Sized),
    space_id: &facets_sync::SpaceId,
    project_id: &str,
) -> Result<Option<StoredHostProjectStructureRecord>, StoreError> {
    Ok(store
        .load_host_project_structure_record(project_id)?
        .filter(|project| project.space_id == *space_id))
}

pub fn require_host_project_in_space(
    store: &mut (impl SpaceProjectStructureStore + ?Sized),
    space_id: &facets_sync::SpaceId,
    project_id: &str,
) -> Result<StoredHostProjectStructureRecord, StoreError> {
    load_host_project_in_space(store, space_id, project_id)?.ok_or(StoreError::ProjectOutsideSpace)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewHostSpaceStructureRecord {
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub color_tone: String,
    pub is_visible: bool,
    pub owner_account_subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredHostSpaceStructureRecord {
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub color_tone: String,
    pub is_visible: bool,
    pub owner_account_subject: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewHostProjectStructureRecord {
    pub project_id: String,
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub is_pinned: bool,
    pub is_accessible: bool,
    pub visible_order: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredHostProjectStructureRecord {
    pub project_id: String,
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub is_pinned: bool,
    pub is_accessible: bool,
    pub visible_order: u64,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DerivedStructureSnapshotPublicationSource {
    pub authority: DocumentLaneAuthorityView,
    pub native_local_head_sequence: u64,
    pub native_accepted_cursor_sequence: u64,
    pub native_history_generation: String,
    pub document_history_generation: String,
    pub document_receive_cursor: u64,
    pub own_document_bootstrap_pending: bool,
    pub space: StoredHostSpaceStructureRecord,
    pub projects: Vec<StoredHostProjectStructureRecord>,
    pub bindings: Vec<StoredSurfaceBinding>,
}

impl std::fmt::Debug for DerivedStructureSnapshotPublicationSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DerivedStructureSnapshotPublicationSource")
            .field("authority", &self.authority)
            .field(
                "native_local_head_sequence",
                &self.native_local_head_sequence,
            )
            .field(
                "native_accepted_cursor_sequence",
                &self.native_accepted_cursor_sequence,
            )
            .field("native_history_generation", &self.native_history_generation)
            .field(
                "document_history_generation",
                &self.document_history_generation,
            )
            .field("document_receive_cursor", &self.document_receive_cursor)
            .field(
                "own_document_bootstrap_pending",
                &self.own_document_bootstrap_pending,
            )
            .field("space", &self.space)
            .field("projects", &self.projects)
            .field("bindings", &self.bindings)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DerivedStructureRetainedNativeUpdate {
    pub local_sequence: u64,
    pub update_bytes: Vec<u8>,
}

impl std::fmt::Debug for DerivedStructureRetainedNativeUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DerivedStructureRetainedNativeUpdate")
            .field("local_sequence", &self.local_sequence)
            .field("update_bytes_len", &self.update_bytes.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DerivedStructureRetainedProjectionUpdate {
    pub local_sequence: u64,
    pub update_bytes: Vec<u8>,
    pub effect: DerivedStructureRetainedProjectionEffect,
}

impl std::fmt::Debug for DerivedStructureRetainedProjectionUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DerivedStructureRetainedProjectionUpdate")
            .field("local_sequence", &self.local_sequence)
            .field("update_bytes_len", &self.update_bytes.len())
            .field("effect", &self.effect)
            .finish()
    }
}

pub struct JoinBundleStructureInstall {
    pub vault_id: String,
    pub settlement: crate::JoinBundleEntrySettlement,
    pub seal_epoch: u64,
    pub snapshot_bytes: Vec<u8>,
    pub retained_projection_updates: Vec<DerivedStructureRetainedProjectionUpdate>,
}

impl std::fmt::Debug for JoinBundleStructureInstall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JoinBundleStructureInstall")
            .field("settlement", &self.settlement)
            .field("seal_epoch", &self.seal_epoch)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivedStructureRetainedProjectionEffect {
    Carrier,
    UpsertProject {
        space: NewHostSpaceStructureRecord,
        project: NewHostProjectStructureRecord,
    },
    AnnounceSurfaceBinding {
        binding: NewSurfaceBinding,
    },
    RemoveSurfaceBinding {
        binding: NewSurfaceBinding,
    },
}

pub struct StructurePublicationFold {
    pub base: Option<crate::StructureSnapshotV2>,
    pub updates: Vec<crate::StoredOpaqueUpdate>,
}
