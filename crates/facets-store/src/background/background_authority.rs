use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBackgroundReminderIntent {
    pub intent_id: String,
    pub reminder_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub title: String,
    pub body: String,
    pub remind_at: String,
    pub recurrence_json: Option<String>,
    pub schedule_generation: String,
    pub intent_generation: String,
    pub grant_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBackgroundReminderIntent {
    pub intent_id: String,
    pub reminder_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub title: String,
    pub body: String,
    pub remind_at: String,
    pub recurrence_json: Option<String>,
    pub schedule_generation: String,
    pub intent_generation: String,
    pub grant_epoch: u64,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderScheduleRegistrationState {
    Scheduled,
    Delivered,
    Dismissed,
    Clicked,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReminderScheduleRegistration {
    pub registration_id: String,
    pub reminder_id: String,
    pub notification_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub route_path: String,
    pub remind_at: String,
    pub schedule_generation: String,
    pub grant_epoch: u64,
    pub read_model_generation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReminderScheduleRegistration {
    pub registration_id: String,
    pub reminder_id: String,
    pub notification_id: String,
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub route_path: String,
    pub remind_at: String,
    pub schedule_generation: String,
    pub grant_epoch: u64,
    pub read_model_generation: String,
    pub registration_state: ReminderScheduleRegistrationState,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundNotificationState {
    Pending,
    Delivered,
    Dismissed,
    Clicked,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBackgroundNotificationRecord {
    pub notification_id: String,
    pub reminder_id: Option<String>,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
    pub route_path: Option<String>,
    pub notification_state: BackgroundNotificationState,
    pub delivered_at: Option<String>,
    pub dismissed_at: Option<String>,
    pub clicked_at: Option<String>,
    pub cancelled_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBackgroundNotificationRecord {
    pub notification_id: String,
    pub reminder_id: Option<String>,
    pub space_id: Option<facets_sync::SpaceId>,
    pub source_project_id: Option<String>,
    pub route_path: Option<String>,
    pub notification_state: BackgroundNotificationState,
    pub delivered_at: Option<String>,
    pub dismissed_at: Option<String>,
    pub clicked_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundCleanupMarkerKind {
    FileProviderSession,
    NotificationSession,
    ReminderRegistration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBackgroundCleanupMarker {
    pub marker_id: String,
    pub marker_kind: BackgroundCleanupMarkerKind,
    pub resource_id: String,
    pub cleanup_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBackgroundCleanupMarker {
    pub marker_id: String,
    pub marker_kind: BackgroundCleanupMarkerKind,
    pub resource_id: String,
    pub cleanup_reason: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

pub(crate) fn validate_reminder_schedule_registration(
    registration: &NewReminderScheduleRegistration,
) -> Result<(), StoreError> {
    if registration.grant_epoch == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::BackgroundBackgroundAuthorityValidateReminderScheduleRegistrationCheckRegistrationGrantEpoch, prior_cause: None });
    }
    Ok(())
}

pub(crate) fn validate_background_reminder_intent(
    intent: &NewBackgroundReminderIntent,
) -> Result<(), StoreError> {
    if intent.grant_epoch == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::BackgroundBackgroundAuthorityValidateBackgroundReminderIntentCheckIntentGrantEpoch, prior_cause: None });
    }
    Ok(())
}

pub(crate) fn validate_background_reminder_intent_replacement_storage_batch(
    intents: &[NewBackgroundReminderIntent],
) -> Result<(), StoreError> {
    for intent in intents {
        crate::validate_required(crate::StoreValidationField::IntentId, &intent.intent_id)?;
        crate::validate_required(crate::StoreValidationField::ReminderId, &intent.reminder_id)?;
        crate::validate_required(crate::StoreValidationField::SpaceId, &intent.space_id)?;
        crate::validate_required(crate::StoreValidationField::Title, &intent.title)?;
        crate::validate_required(crate::StoreValidationField::Body, &intent.body)?;
        crate::validate_required(crate::StoreValidationField::RemindAt, &intent.remind_at)?;
        crate::validate_required(
            crate::StoreValidationField::ScheduleGeneration,
            &intent.schedule_generation,
        )?;
        crate::validate_required(
            crate::StoreValidationField::IntentGeneration,
            &intent.intent_generation,
        )?;
        validate_background_reminder_intent(intent)?;
    }
    Ok(())
}

pub(crate) fn validate_background_notification_record(
    notification: &NewBackgroundNotificationRecord,
) -> Result<(), StoreError> {
    match notification.notification_state {
        BackgroundNotificationState::Pending => {
            require_notification_timestamp_absent(
                crate::StoreValidationField::DeliveredAt,
                &notification.delivered_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::DismissedAt,
                &notification.dismissed_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::ClickedAt,
                &notification.clicked_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::CancelledAt,
                &notification.cancelled_at,
            )
        }
        BackgroundNotificationState::Delivered => {
            require_notification_timestamp_present(
                crate::StoreValidationField::DeliveredAt,
                &notification.delivered_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::DismissedAt,
                &notification.dismissed_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::ClickedAt,
                &notification.clicked_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::CancelledAt,
                &notification.cancelled_at,
            )
        }
        BackgroundNotificationState::Dismissed => {
            require_notification_timestamp_present(
                crate::StoreValidationField::DismissedAt,
                &notification.dismissed_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::ClickedAt,
                &notification.clicked_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::CancelledAt,
                &notification.cancelled_at,
            )
        }
        BackgroundNotificationState::Clicked => {
            require_notification_timestamp_present(
                crate::StoreValidationField::ClickedAt,
                &notification.clicked_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::DismissedAt,
                &notification.dismissed_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::CancelledAt,
                &notification.cancelled_at,
            )
        }
        BackgroundNotificationState::Cancelled => {
            require_notification_timestamp_present(
                crate::StoreValidationField::CancelledAt,
                &notification.cancelled_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::DismissedAt,
                &notification.dismissed_at,
            )?;
            require_notification_timestamp_absent(
                crate::StoreValidationField::ClickedAt,
                &notification.clicked_at,
            )
        }
    }
}

fn require_notification_timestamp_present(
    label: crate::StoreValidationField,
    value: &Option<String>,
) -> Result<(), StoreError> {
    if value.is_none() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::NotificationTimestampRequired(label),
        ));
    }
    Ok(())
}

fn require_notification_timestamp_absent(
    label: crate::StoreValidationField,
    value: &Option<String>,
) -> Result<(), StoreError> {
    if value.is_some() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::NotificationTimestampForbidden(label),
        ));
    }
    Ok(())
}

pub fn stored_background_reminder_intent_as_new(
    intent: StoredBackgroundReminderIntent,
) -> NewBackgroundReminderIntent {
    NewBackgroundReminderIntent {
        intent_id: intent.intent_id,
        reminder_id: intent.reminder_id,
        space_id: intent.space_id,
        source_project_id: intent.source_project_id,
        title: intent.title,
        body: intent.body,
        remind_at: intent.remind_at,
        recurrence_json: intent.recurrence_json,
        schedule_generation: intent.schedule_generation,
        intent_generation: intent.intent_generation,
        grant_epoch: intent.grant_epoch,
    }
}
