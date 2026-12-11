#[path = "background/account_notifications.rs"]
mod account_notifications;
#[path = "background/background_window_attachment.rs"]
mod attach;
#[path = "background/background_workspace_authority_source.rs"]
mod authority;
#[path = "background/background_kernel_lifecycle.rs"]
mod kernel;
#[path = "background/notification_router.rs"]
mod notification_router;
#[path = "background/reminder_recurrence.rs"]
mod reminder_recurrence;
#[path = "background/reminder_scheduler.rs"]
mod reminder_scheduler;
#[path = "background/background_runtime_facade.rs"]
mod runtime_facade;
#[path = "background/background_kernel_state.rs"]
mod state;
#[path = "background/background_store_access.rs"]
mod store;
#[path = "background/background_kernel_contracts.rs"]
mod types;

pub use account_notifications::ConflictingCarrierNotificationDetails;
pub use facets_runtime_foundation::BackgroundDenial;
pub use facets_runtime_foundation::{
    Activity, AlertChoice, AlertClock, AlertKind, Group, InviteNotice, MemberNotice, Notice,
    Notification, Presentation, Timed,
};
pub use kernel::BackgroundKernel;
pub use notification_router::BackgroundNotificationRoute;

pub use store::BackgroundStoreHandle;
pub use types::{
    BackgroundContinuityState, BackgroundKernelMode, BackgroundKernelStatus,
    BackgroundNotificationAuthorization, BackgroundNotificationHandoff,
    BackgroundNotificationPresentation, BackgroundNotificationShowRequest,
    BackgroundPlatformAction, BackgroundReminderCancelRequest, BackgroundReminderDeliveryRequest,
    BackgroundReminderScheduleRequest, BackgroundServiceSnapshot, LocalReminderState,
    SpaceReminderIntent, UpcomingReminder,
};

#[path = "background/background_runtime_host.rs"]
mod background_runtime_host;
pub use background_runtime_host::BackgroundRuntimeHost;

pub struct RuntimeBackground<'a, H: BackgroundRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    background_kernel: &'a BackgroundKernel,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: BackgroundRuntimeHost + ?Sized> RuntimeBackground<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        background_kernel: &'a BackgroundKernel,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            background_kernel,
            diagnostics,
            host,
        }
    }
}
