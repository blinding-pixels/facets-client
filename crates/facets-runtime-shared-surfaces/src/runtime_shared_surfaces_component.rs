#[path = "shared_surfaces/home_capture.rs"]
pub(crate) mod home_capture;
pub(crate) use facets_runtime_foundation::runtime_foundation::host_mutations;
#[path = "shared_surfaces/notices_publication.rs"]
pub(crate) mod notices_publication;
#[path = "shared_surfaces/operational_records.rs"]
pub(crate) mod operational_records;
#[path = "shared_surfaces/operational_text.rs"]
pub(crate) mod operational_text;
#[path = "shared_surfaces/quick_thoughts_publication.rs"]
pub(crate) mod quick_thoughts_publication;
#[path = "shared_surfaces/space_operational_stream.rs"]
pub(crate) mod space_operational_stream;

pub use home_capture::{
    CaptureDraft, CaptureEventSchedule, CaptureResolutionWarning, CaptureScope, CaptureSubmission,
    CaptureTaskDue, DismissShellQuickThoughtRequest, HomeRead, MarkShellNotificationReadRequest,
    ParsedCapture, ParsedCaptureDraft, RecordCaptureSpaceRequest, ResolveCaptureRequest,
    ResolvedCapture, ShellMutationSubmission, ShellProfileSnapshot, ShellStateSnapshot,
    SpaceScopedParsedCapture, SubmitCaptureRequest,
};
pub use host_mutations::{
    load_replayed_host_mutation_generation, load_replayed_host_mutation_payload,
    new_applied_host_mutation_entry, next_host_mutation_generation, parse_host_mutation_envelope,
    record_applied_host_mutation, record_applied_host_mutation_with_payload,
    serialize_host_mutation_envelope, validate_host_client_mutation_id, HostMutationEnvelope,
};
pub use operational_records::{
    apply_operational_mutation, operational_activity_alerting,
    operational_entity_id_for_client_mutation, operational_item_alerts_account,
    operational_mutation_alerts_members, operational_search_rows, project_operational_records,
    OperationalActivity, OperationalActivityVerb, OperationalEventRecord, OperationalEventSchedule,
    OperationalItemKind, OperationalMutation, OperationalMutationRefusal, OperationalRecords,
    OperationalReminderLifecycle, OperationalReminderRecord, OperationalReminderSchedule,
    OperationalTaskDue, OperationalTaskRecord, OperationalTaskState, OperationalTaskStatus,
};

pub struct RuntimeSharedSurfaces<'a, H: SharedSurfacesRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

use crate::runtime_capabilities::RuntimeSpaceAccess;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::RuntimeStoreAccessError;

pub trait SharedSurfacesRuntimeHost:
    RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeAccountRecordSealing
    + crate::runtime_capabilities::RuntimeRemoteChangePresentation
{
    fn enroll_derived_sync_stream_from_verified_authority(
        &self,
        space_id: &facets_sync::SpaceId,
        derived_stream_id: &str,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError>;

    fn capture_target_spaces_read_model(
        &self,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::spaces_read_model_query_vocabulary::QuerySpacesReadModelResponse,
        RuntimeStoreAccessError,
    >;

    fn show_arrived_notices(&self, notices: Vec<facets_store::AccountNotification>);
}
