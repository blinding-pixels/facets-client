#[path = "bootstrap/records.rs"]
mod records;
#[path = "bootstrap/account_recovery_phrase_bootstrap.rs"]
mod recovery_phrase;
#[path = "bootstrap/unlock_key_binding.rs"]
mod unlock_key_binding;

pub use unlock_key_binding::set_unlock_key_binding_fields;

pub use records::{bootstrap_record_from_snapshot, vault_root_wrap_from_metadata};
pub use recovery_phrase::normalized_restore_phrase;
