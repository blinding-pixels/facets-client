#![deny(unreachable_pub)]

#[path = "runtime_spaces_read_model_component.rs"]
pub mod spaces_read_model;
use facets_runtime_foundation::runtime_foundation::background_delivery_contracts::DeliveredInviteDiscoverySnapshot;
use facets_runtime_foundation::runtime_foundation::invite_admission_refusal_vocabulary::InviteAdmissionRefusal;
use facets_runtime_foundation::runtime_foundation::manual_verification_api_vocabulary::{
    BeginManualVerificationForMemberRequest, BeginManualVerificationReport,
    BeginManualVerificationRequest,
};
use facets_runtime_foundation::{runtime_authority, runtime_capabilities, runtime_foundation};
use facets_runtime_foundation::{
    IdentityAssertionPublicationTransport, InvitePackageRelayTransport,
    RecipientKeyPackagePoolTransport,
};
use facets_runtime_foundation::{
    LocalRuntimeStore, LocalStoreHandle, RuntimeDiagnosticErrorClass, RuntimeStoreAccessError,
    SecurityFailureCode, SyncGateRefusal,
};
use spaces_read_model::*;

use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::RuntimeDiagnosticStage;
