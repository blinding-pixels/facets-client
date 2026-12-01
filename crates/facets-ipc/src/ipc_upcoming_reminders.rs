use facets_runtime::{FacetsRuntime, SyncGateRefusal, UpcomingReminder};
use facets_sync::SpaceId;
use serde::Serialize;

use crate::errors::sync_gate_refusal_space_authority_refusal;
use crate::OpaqueStoreErrorDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpcomingReminderDto {
    pub reminder_id: String,
    pub space_id: SpaceId,
    pub space_name: Option<String>,
    pub source_project_id: Option<String>,
    pub title: String,
    pub remind_at: String,
    pub fires_in_ms: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryUpcomingRemindersResponseDto {
    pub reminders: Vec<UpcomingReminderDto>,
}

impl From<UpcomingReminder> for UpcomingReminderDto {
    fn from(reminder: UpcomingReminder) -> Self {
        Self {
            reminder_id: reminder.reminder_id,
            space_id: reminder.space_id,
            space_name: reminder.space_name,
            source_project_id: reminder.source_project_id,
            title: reminder.title,
            remind_at: reminder.remind_at,
            fires_in_ms: reminder.fires_in_ms,
        }
    }
}

pub fn query_upcoming_reminders(
    runtime: &FacetsRuntime,
) -> Result<QueryUpcomingRemindersResponseDto, OpaqueStoreErrorDto> {
    runtime
        .background()
        .background_upcoming_reminders()
        .map(|reminders| QueryUpcomingRemindersResponseDto {
            reminders: reminders.into_iter().map(Into::into).collect(),
        })
        .map_err(|denial| OpaqueStoreErrorDto {
            reason: sync_gate_refusal_space_authority_refusal(
                runtime,
                &SyncGateRefusal::from(denial),
            )
            .reason(),
            diagnostic: denial.diagnostic_class(),
        })
}
