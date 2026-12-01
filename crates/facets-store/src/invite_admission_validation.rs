mod authority_claim_epoch_guard;
mod canonical_payload_binding;
mod device_admission_validation;
mod invite_claim_validation;
mod provenance_validation;
mod terminal_state_validation;

pub use authority_claim_epoch_guard::AuthorityClaimEpochRejection;
pub(crate) use authority_claim_epoch_guard::{
    validate_authority_claim_epoch, AuthorityClaimEpochMode, AuthorityClaimRequestedDevice,
};
pub(crate) use canonical_payload_binding::normalize_optional_claim_handle;
pub use canonical_payload_binding::{
    bind_device_admission_approval_canonical_payload,
    bind_device_admission_request_canonical_payload, bind_invite_canonical_payload,
};
pub use device_admission_validation::find_active_member_for_account;
pub(crate) use device_admission_validation::{
    approval_binding_matches, request_binding_matches, validate_device_admission_approval_record,
    validate_device_admission_request_record,
};
pub use invite_claim_validation::invite_record_canonical_payload_hash;
pub(crate) use invite_claim_validation::{
    invite_binding_matches, invite_state_carries_claim_material,
    invite_state_retains_pruned_claim_binding, validate_invite_record,
    validate_space_snapshot_for_invite,
};
pub(crate) use provenance_validation::validate_authority_grant_provenance_record;
pub(crate) use terminal_state_validation::{
    identifier_is_valid, is_terminal_admission_state, is_terminal_invite_state,
    map_admission_terminal, map_invite_terminal, validate_identifier,
};
