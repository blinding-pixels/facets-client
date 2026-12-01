#[path = "mls/application_diagnostics.rs"]
pub mod application_diagnostics;
#[path = "mls/control_admission.rs"]
pub mod control_admission;
#[path = "mls/device_authority.rs"]
pub mod device_authority;
#[path = "mls/epoch_advance.rs"]
pub mod epoch_advance;
#[path = "mls/local_publish.rs"]
pub mod local_publish;
#[path = "mls/sync_application_messages.rs"]
pub mod sync_application_messages;

#[path = "mls/mls_runtime_host.rs"]
mod mls_runtime_host;
pub use mls_runtime_host::{
    MlsControlPersistenceHost, MlsEpochCourierHost, MlsRuntimeHost, MlsSpaceAdmissionHost,
    MlsSyncPublicationHost,
};

pub struct RuntimeMls<'a, H: MlsRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host_vault_material: &'a std::sync::Mutex<Option<facets_crypto::LocalRootSecret>>,
    openmls_application_diagnostics:
        &'a std::sync::Mutex<application_diagnostics::OpenMlsApplicationDiagnosticObserver>,
    host: &'a H,
}

impl<'a, H: MlsRuntimeHost + ?Sized> RuntimeMls<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host_vault_material: &'a std::sync::Mutex<Option<facets_crypto::LocalRootSecret>>,
        openmls_application_diagnostics: &'a std::sync::Mutex<
            application_diagnostics::OpenMlsApplicationDiagnosticObserver,
        >,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            host_vault_material,
            openmls_application_diagnostics,
            host,
        }
    }
}

#[path = "mls/mls_received_epoch_application.rs"]
pub mod mls_received_epoch_application;

#[path = "mls/mls_head_attestation_authoring.rs"]
pub mod mls_head_attestation_authoring;

#[path = "mls/mls_membership_commit_artifact_packaging.rs"]
pub mod mls_membership_commit_artifact_packaging;

#[path = "mls/removal_commit_cutoff.rs"]
pub mod removal_commit_cutoff;

#[path = "mls/space_access_transitions.rs"]
pub mod space_access_transitions;
