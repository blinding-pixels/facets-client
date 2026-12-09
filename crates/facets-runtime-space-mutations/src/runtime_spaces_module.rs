#[path = "spaces/atomic_admission.rs"]
pub mod atomic_admission;
#[path = "spaces/join_bundle_send.rs"]
pub(crate) mod join_bundle_send;
#[path = "spaces/join_bundle_structure_entry.rs"]
mod join_bundle_structure_entry;
pub use join_bundle_send::{JoinBundleSends, JOIN_BUNDLE_SEND_WORKERS};
#[path = "spaces/projection_snapshots.rs"]
pub mod projection_snapshots;
#[path = "spaces/space_capability_projection.rs"]
pub mod space_capability_projection;
#[path = "spaces/space_deletion.rs"]
pub(crate) mod space_deletion;
#[path = "spaces/space_device_key_refresh.rs"]
pub(crate) mod space_device_key_refresh;
#[path = "spaces/space_forget.rs"]
pub(crate) mod space_forget;
#[path = "spaces/space_membership_authorization.rs"]
pub mod space_membership_authorization;
#[path = "spaces/space_membership_transition.rs"]
pub mod space_membership_transition;
#[path = "spaces/space_moved_device_retirement.rs"]
mod space_moved_device_retirement;
#[path = "spaces/space_project_mutations.rs"]
pub(crate) mod space_project_mutations;
#[path = "spaces/structure_snapshot_document_baseline.rs"]
pub(crate) mod structure_snapshot_document_baseline;

pub use space_deletion::{DeleteSpaceRequest, ForgetSpaceResult};
pub use space_device_key_refresh::SPACE_EPOCH_REFRESH_INTERVAL_MS;
pub use space_forget::ForgetSpaceRequest;
pub use space_project_mutations::{
    CreateProjectRequest, CreateProjectResult, CreateSpaceRequest, CreateSpaceResult,
    ReorderSpaceProjectsRequest, SpaceProjectMutationRefusal, SpaceProjectMutationResult,
    SpaceProjectMutationStatus, SurfaceBindingReconciliationReport,
};

#[path = "spaces/spaces_runtime_host.rs"]
pub(crate) mod spaces_runtime_host;
pub use spaces_runtime_host::{
    SpacesAdmissionExecutionHost, SpacesMembershipRecoveryHost, SpacesMlsPublicationHost,
    SpacesRuntimeHost, SpacesStructureExchangeHost, SpacesStructureReceiveCourierHost,
};

pub struct RuntimeSpaces<'a, H: SpacesRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    space_project_structure_mutation:
        &'a facets_runtime_foundation::bootstrap::operation_gate::OperationGate,
    join_bundle_sends: &'a join_bundle_send::JoinBundleSends,
    host: &'a H,
}

impl<'a, H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        space_project_structure_mutation: &'a facets_runtime_foundation::bootstrap::operation_gate::OperationGate,
        join_bundle_sends: &'a join_bundle_send::JoinBundleSends,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            space_project_structure_mutation,
            join_bundle_sends,
            host,
        }
    }
}

#[path = "spaces/spaces_courier_registration.rs"]
mod spaces_courier_registration;
pub use spaces_courier_registration::register_spaces_courier_receivers;

impl<H: SpacesRuntimeHost + ?Sized> crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    for RuntimeSpaces<'_, H>
{
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.host.sync_service_status()
    }
    fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        self.diagnostics.record_store_error_causes(stage, error);
    }
    fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) {
        self.diagnostics.record_runtime_operation_error(event)
    }
}

#[path = "spaces/scope_closed_notice_delivery.rs"]
pub mod scope_closed_notice_delivery;
#[path = "spaces/space_directory_publication.rs"]
mod space_directory_publication;
#[path = "spaces/space_directory_return_recipient.rs"]
mod space_directory_return_recipient;
#[path = "spaces/space_membership_relay_reconciliation.rs"]
pub mod space_membership_relay_reconciliation;
#[path = "spaces/space_paid_billing_refresh.rs"]
mod space_paid_billing_refresh;
#[path = "spaces/space_storage_usage_refresh.rs"]
mod space_storage_usage_refresh;

#[path = "spaces/removed_member_catchup.rs"]
pub mod removed_member_catchup;

#[path = "spaces/space_membership_sync_progress.rs"]
pub mod space_membership_sync_progress;
pub use spaces_courier_registration::SpacesCourierReceiveHost;
