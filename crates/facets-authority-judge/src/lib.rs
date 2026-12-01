#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]
#![deny(unreachable_pub)]

mod authority;
mod files_tree_first_admission;
mod head_attestation;
mod received_row_verdict;
mod removed_device_row_line;
mod row_settlement_policy;

pub use authority::{
    authenticate_retained_replay_envelope_with_cursor, authorize_epoch_ahead_control_envelope,
    device_grant_intervals_are_disjoint, device_grant_is_valid_at,
    evaluate_historical_reauthor_source, evaluate_publish_envelope, evaluate_replay_envelope,
    parse_relay_signed_header, relay_signed_header_is_signed_by_device,
    validate_current_replay_frontier, EnvelopeAuthorSignature,
};
pub use files_tree_first_admission::admit_verified_files_tree_payload;
pub use head_attestation::head_attestation_binding_matches;
pub use received_row_verdict::{
    AuthorityHold, AuthorityOrigin, AuthorityRejection, AuthorityVerdict,
};
pub use removed_device_row_line::{removal_manifest_signed_message, removed_device_row_line};
pub use row_settlement_policy::{classify_row, classify_unapplied_row, RowOutcome};

pub mod removal_manifest;
