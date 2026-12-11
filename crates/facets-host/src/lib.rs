#![deny(unreachable_pub)]
#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
mod account;
mod background_sync;
mod backup;
mod command_host;
mod device_link;
pub mod diagnostics;
mod dispatch;
mod document_editor;
mod documents;
mod feedback;
mod files;
mod manual_verification;
mod recovery_phrase;
mod shell;
mod sounds;
mod spaces;
mod status;
mod sync_link;
mod unlock;
mod unlock_failure_projection;
mod vault;

pub use account::*;
pub use background_sync::{
    app_leaving, app_returned, background_sync, register_for_pushes, BackgroundSyncOutcome,
};
pub use backup::{
    facets_backup_create_cloud, facets_backup_query_cloud_status, facets_backup_restore_from_cloud,
    facets_backup_restore_from_native_file, facets_backup_save_to_native_file,
    record_backup_diagnostic, record_backup_restore_diagnostic, CLOUD_RESTORE_COMMAND,
};
pub use command_host::{
    open_host_services, present, present_and_sync, present_local_bridge_change,
    present_local_change, refresh_only, refused_while_locked, CaptureApplySave, CommandHost,
    PickedFileKind, RuntimeRefresh, ALL_RUNTIME_SURFACES, COMMANDS_ALLOWED_WHILE_LOCKED,
    LOCKED_COMMAND_REFUSAL,
};
pub use device_link::{
    facets_account_add_device, facets_vault_link_this_device, DeviceLinkCodeEntry, DeviceLinkScreen,
};
pub use diagnostics::{facets_diagnostics_prepare_problem_report, facets_diagnostics_status};
use dispatch::dispatch_json;
pub use document_editor::{document_editor_event, document_editor_send, DOCUMENT_EDITOR_COMMANDS};
pub use documents::*;
pub use feedback::{facets_feedback_send, FEEDBACK_URL};
pub use files::*;
pub use manual_verification::{
    facets_account_begin_manual_verification_for_member,
    facets_account_confirm_manual_verification, response_to_outcome,
    ManualVerificationHelperRequest, ManualVerificationHelperResponse,
    NativeManualVerificationOutcome, CANCELLED_REASON, HELPER_FAILURE_REASON,
};
use recovery_phrase::with_entered_words;
pub use recovery_phrase::{
    facets_account_reveal_recovery_phrase, EnteredRecoveryPhrase, RecoveryPhraseEntry,
    RecoveryPhraseEntryPurpose, RecoveryPhraseScreen,
};
pub use shell::*;
pub use sounds::{facets_notification_sound_save, notification_sound};
pub use spaces::*;
pub use status::*;
pub use sync_link::{
    facets_account_open_sync_link, facets_account_poll_sync_link_outcome,
    is_sync_link_callback_url, receive_sync_link_callback, sync_link_callback_handling,
    DesktopSyncLinkCoordinator, SyncLinkCallback, SyncLinkCallbackHandling,
};
pub use unlock::{
    command_report_reason, platform_unlock_prompt_reason, run_runtime,
    take_platform_unlock_response, PlatformUnlockCeremony, PlatformUnlockKey,
    PlatformUnlockLockCancellation, PlatformUnlockOperation, PlatformUnlockTransportFailure,
    UnlockOrchestrator,
};
pub use vault::*;
