#[path = "security_engine/security_account_sealed_records.rs"]
mod account_sealed_records;
#[path = "security_engine/security_background_wrap.rs"]
mod background_wrap;
#[path = "security_engine/security_vault_bootstrap.rs"]
mod bootstrap;
#[path = "security_engine/engine_authority.rs"]
mod engine_authority;
#[path = "security_engine/invite_admission.rs"]
pub(crate) mod invite_admission;
#[path = "security_engine/security_manual_verification_ceremony.rs"]
mod manual_verification;
#[path = "security_engine/manual_verification_api.rs"]
mod manual_verification_api;
#[path = "security_engine/security_vault_recovery.rs"]
mod recovery;
#[path = "security_engine/security_space_capability_grants.rs"]
mod space_capability;
#[path = "security_engine/security_space_grant_persistence.rs"]
mod space_grants;
#[path = "security_engine/security_space_member_credentials.rs"]
mod space_member_credentials;
#[path = "security_engine/security_operation_outcomes.rs"]
mod status;
#[path = "security_engine/security_vault_lifecycle.rs"]
mod vault;

pub use account_sealed_records::{
    open_own_account_record, own_account_record_client_mutation_id, own_account_record_locator,
    seal_own_account_record,
};
pub use background_wrap::BackgroundOpenKeyring;
pub use engine_authority::SecurityEngine;
pub use invite_admission::align_local_account_authority_to_pinned_generation;
pub use manual_verification_api::{
    BeginManualVerificationForMemberRequest, BeginManualVerificationReport,
    BeginManualVerificationRequest, ConfirmManualVerificationRequest,
    ManualVerificationNativeDisplay,
};
pub use recovery::{recovery_phrase_words_public_key, verify_recovery_phrase_with_committed_wrap};

use crate::SecurityFailureCode;
pub(crate) use manual_verification_api::ConfirmManualVerificationReport;
pub use space_capability::SpaceCapabilitySnapshotRefusal;
pub use space_grants::runtime_grant_from_stored;
pub use space_member_credentials::{
    invite_admission_mailbox_capability_for_delivered_package,
    invite_admission_mailbox_capability_for_issued_invite, invite_member_registration_token,
    invited_participant_id_for_token, open_invite_admission_mailbox_welcome_for_delivered_package,
    open_seat_label_for_delivered_package, open_seat_label_for_issued_invite,
    returning_device_space_label, seal_invite_admission_mailbox_welcome_for_issued_invite,
    sign_space_member_request, sign_space_member_subscription,
    DeliveredInviteMailboxCapabilityError, SpaceMemberRequestToSign, SpaceMemberSubscriptionToSign,
};
pub(crate) use status::SecurityGrantOutcome;
pub use status::{SecurityFailure, SecurityUnlockOutcome};

#[path = "security_engine/security_engine_runtime_host.rs"]
mod security_engine_runtime_host;
pub use security_engine_runtime_host::SecurityEngineRuntimeHost;

pub struct RuntimeSecurityEngine<'a, H: SecurityEngineRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    security: &'a SecurityEngine,
    manual_verification_sessions:
        &'a crate::native_secret_sessions::ManualVerificationSessionRegistry,
    host: &'a H,
}

impl<'a, H: SecurityEngineRuntimeHost + ?Sized> RuntimeSecurityEngine<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        security: &'a SecurityEngine,
        manual_verification_sessions: &'a crate::native_secret_sessions::ManualVerificationSessionRegistry,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            security,
            manual_verification_sessions,
            host,
        }
    }
}
#[path = "security_engine/security_engine_policy_host.rs"]
mod security_engine_policy_host;
pub use security_engine_policy_host::SecurityEnginePolicyHost;
