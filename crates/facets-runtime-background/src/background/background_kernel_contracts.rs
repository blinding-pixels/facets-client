#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundKernelMode {
    Inactive,
    Attached,
    Detached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundContinuityState {
    Inactive,
    Ready,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundServiceSnapshot {
    pub sync: BackgroundContinuityState,
    pub reminder_scheduler: BackgroundContinuityState,
    pub notification_router: BackgroundContinuityState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundKernelStatus {
    pub mode: BackgroundKernelMode,
    pub keepalive_active: bool,
    pub attached_windows: Vec<String>,
    pub services: BackgroundServiceSnapshot,
    pub notifications_blocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundReminderScheduleRequest {
    pub registration_id: String,
    pub notification_id: String,
    pub title: String,
    pub remind_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundNotificationPresentation {
    Full,
    LockedMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundNotificationAuthorization {
    Granted,
    Denied,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundNotificationHandoff<T> {
    Refused,
    Obsolete,
    AuthorizationDenied,
    ProviderUnavailable,
    HandedOff(T),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundReminderDeliveryRequest {
    pub notification_id: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub category: &'static str,
    pub presentation: BackgroundNotificationPresentation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundReminderCancelRequest {
    pub notification_id: String,
    pub cleanup_reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundNotificationShowRequest {
    pub notification_id: String,
    pub words: crate::Presentation,
    pub route_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundPlatformAction {
    ReconcileReminders,
    ScheduleReminder(BackgroundReminderScheduleRequest),
    CancelReminder(BackgroundReminderCancelRequest),
    ShowNotification(BackgroundNotificationShowRequest),
    WithdrawAllReminders,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceReminderIntent {
    pub reminder_id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub remind_at: String,
    pub schedule_generation: String,
    pub recurrence_json: Option<String>,
}

pub(crate) const REMINDER_NOTIFICATION_PREFIX: &str = "reminder:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingReminder {
    pub reminder_id: String,
    pub space_id: facets_sync::SpaceId,
    pub space_name: Option<String>,
    pub source_project_id: Option<String>,
    pub title: String,
    pub occurrence: String,
    pub occurs_at: chrono::DateTime<chrono::Utc>,
    pub dated: bool,
    pub remind_at: String,
    pub fires_at: chrono::DateTime<chrono::Utc>,
    pub fires_in_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalReminderState {
    pub space_id: facets_sync::SpaceId,
    pub reminder_id: String,
    pub schedule_generation: String,
    pub state: facets_store::BackgroundNotificationState,
    pub next_remind_at: Option<String>,
}
