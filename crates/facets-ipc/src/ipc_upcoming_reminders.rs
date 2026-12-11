use facets_runtime::{
    AlertChoice, AlertClock, AlertKind, FacetsRuntime, Notification, SyncGateRefusal, Timed,
    UpcomingReminder,
};
use facets_sync::SpaceId;
use serde::Serialize;

use crate::errors::sync_gate_refusal_space_authority_refusal;
use crate::{OpaqueStoreErrorDto, ReminderAlertActionDto, ReminderSnoozeDto};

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
    pub body: String,
    pub category: String,
    pub quiet_category: String,
    pub hidden: String,
    pub surface: String,
    pub item_id: String,
    pub occurrence: String,
    pub remind_at: String,
    pub fires_in_ms: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AlertCategoryDto {
    pub id: String,
    pub actions: Vec<AlertActionDto>,
    pub placeholder: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AlertActionDto {
    pub id: String,
    pub title: String,
    pub opens: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NoticeAlert {
    pub space_id: SpaceId,
    pub reminder_id: String,
    pub surface: String,
    pub item_id: String,
    pub source_project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NoticeWords {
    pub title: String,
    pub body: String,
    pub category: String,
    pub quiet_category: String,
    pub hidden: String,
}

impl From<&facets_runtime::Presentation> for NoticeWords {
    fn from(words: &facets_runtime::Presentation) -> Self {
        Self {
            title: words.title.clone(),
            body: words.body.clone(),
            category: words.category.into(),
            quiet_category: words.quiet_category.into(),
            hidden: words.hidden.clone(),
        }
    }
}

pub fn alert_not_applied(alert_id: &str, title: String, reason: String) -> NoticeWords {
    let item = AlertKind::of(alert_id).0;
    let notice = facets_runtime::Notice::AlertNotApplied {
        item,
        title,
        reason,
    };
    NoticeWords::from(&facets_runtime::Notification::Notice(notice).present())
}

pub fn notice_alert(notification_id: &str, route_path: Option<&str>) -> Option<NoticeAlert> {
    let (space_id, alert_id) = AlertKind::of_activity(notification_id)?;
    let (kind, item_id) = AlertKind::of(alert_id);
    Some(NoticeAlert {
        source_project_id: crate::home_read_model::conversions::notification_target(
            Some(&space_id),
            route_path,
        )
        .and_then(|target| target.source_project_id),
        space_id,
        reminder_id: alert_id.into(),
        surface: kind.surface().into(),
        item_id: item_id.into(),
    })
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AlertResponseDto {
    Open,
    Act { action: ReminderAlertActionDto },
}

pub fn alert_response(action_id: &str, device_time_zone: String) -> Option<AlertResponseDto> {
    let action = match AlertChoice::from_id(action_id)? {
        AlertChoice::Open => return Some(AlertResponseDto::Open),
        AlertChoice::Done => ReminderAlertActionDto::Done,
        AlertChoice::SnoozeFifteenMinutes => ReminderAlertActionDto::Snooze {
            until: ReminderSnoozeDto::InFifteenMinutes,
        },
        AlertChoice::SnoozeInAnHour => ReminderAlertActionDto::Snooze {
            until: ReminderSnoozeDto::InAnHour,
        },
        AlertChoice::SnoozeTomorrow => ReminderAlertActionDto::Snooze {
            until: ReminderSnoozeDto::Tomorrow { device_time_zone },
        },
    };
    Some(AlertResponseDto::Act { action })
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryUpcomingRemindersResponseDto {
    pub reminders: Vec<UpcomingReminderDto>,
    pub categories: Vec<AlertCategoryDto>,
}

pub fn alert_clock(
    runtime: &FacetsRuntime,
    device_time_zone: &str,
    device_twenty_four_hour: bool,
) -> AlertClock {
    match runtime.query_account_settings() {
        Ok(settings) => settings.alert_clock(device_time_zone, device_twenty_four_hour),
        Err(error) => {
            drop(error);
            AlertClock {
                time_zone: device_time_zone.to_string(),
                twenty_four_hour: device_twenty_four_hour,
            }
        }
    }
}

fn upcoming(reminder: UpcomingReminder, clock: &AlertClock) -> UpcomingReminderDto {
    let (kind, item_id) = AlertKind::of(&reminder.reminder_id);
    let words = Notification::Timed(Timed {
        kind,
        title: reminder.title,
        space: reminder.space_name.clone().unwrap_or_default(),
        at: reminder.occurs_at,
        dated: reminder.dated,
        shown_at: Some(reminder.fires_at),
        clock: clock.clone(),
    })
    .present();
    UpcomingReminderDto {
        title: words.title,
        body: words.body,
        category: words.category.into(),
        quiet_category: words.quiet_category.into(),
        hidden: words.hidden,
        surface: kind.surface().into(),
        item_id: item_id.into(),
        reminder_id: reminder.reminder_id,
        space_id: reminder.space_id,
        space_name: reminder.space_name,
        source_project_id: reminder.source_project_id,
        occurrence: reminder.occurrence,
        remind_at: reminder.remind_at,
        fires_in_ms: reminder.fires_in_ms,
    }
}

pub fn query_upcoming_reminders(
    runtime: &FacetsRuntime,
    device_time_zone: &str,
    device_twenty_four_hour: bool,
) -> Result<QueryUpcomingRemindersResponseDto, OpaqueStoreErrorDto> {
    let clock = alert_clock(runtime, device_time_zone, device_twenty_four_hour);
    runtime
        .background()
        .background_upcoming_reminders()
        .map(|reminders| QueryUpcomingRemindersResponseDto {
            reminders: reminders
                .into_iter()
                .map(|reminder| upcoming(reminder, &clock))
                .collect(),
            categories: AlertKind::categories()
                .map(|(id, choices, group)| AlertCategoryDto {
                    id: id.into(),
                    placeholder: group.placeholder(),
                    actions: choices
                        .iter()
                        .map(|choice| AlertActionDto {
                            id: choice.id().into(),
                            title: choice.title().into(),
                            opens: *choice == AlertChoice::Open,
                        })
                        .collect(),
                })
                .collect(),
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
