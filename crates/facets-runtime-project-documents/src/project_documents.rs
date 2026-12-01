#[path = "project_documents/project_documents_runtime_host.rs"]
mod project_documents_runtime_host;
pub use project_documents_runtime_host::{ProjectDocumentCourierHost, ProjectDocumentsRuntimeHost};
#[path = "project_documents/project_document_courier_receivers.rs"]
mod project_document_courier_receivers;
#[path = "project_documents/project_document_held_part_replay.rs"]
mod project_document_held_part_replay;
#[path = "project_documents/project_document_join_installation.rs"]
pub mod project_document_join_installation;
#[path = "project_documents/project_document_join_publication_search.rs"]
mod project_document_join_publication_search;
#[path = "project_documents/project_document_pruned_history_probe.rs"]
mod project_document_pruned_history_probe;
pub use project_document_join_publication_search::DocumentJoinPublicationSearches;
#[path = "project_documents/project_document_lane_authorship.rs"]
mod project_document_lane_authorship;
#[path = "project_documents/project_document_lane_replay_apply.rs"]
mod project_document_lane_replay_apply;
#[path = "project_documents/project_document_update_part_codec.rs"]
pub(crate) mod project_document_update_part_codec;
pub use project_document_courier_receivers::register_document_courier_receivers;
pub use project_document_held_part_replay::DocumentLanePageParts;
pub use project_document_lane_authorship::{
    removal_freeze_head_stream_ids, space_document_lane_space_id, DocumentLaneAuthorship,
    JoinBundleSealer,
};
pub use project_document_lane_authorship::{space_document_lane_id, DocumentLaneAuthorshipError};
pub use project_document_lane_replay_apply::DocumentLaneReplayReceipt;
pub use project_document_update_part_codec::DOCUMENT_UPDATE_MAX_BYTES;

pub struct RuntimeProjectDocuments<'a, H: ProjectDocumentsRuntimeHost> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    join_publication_searches: &'a DocumentJoinPublicationSearches,
    host: &'a H,
}

pub use project_document_lane_authorship::reserved_document_lane_body_kind;

impl<'a, H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        join_publication_searches: &'a DocumentJoinPublicationSearches,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            join_publication_searches,
            host,
        }
    }
}
pub use project_document_courier_receivers::ProjectDocumentCourierReceiveHost;
