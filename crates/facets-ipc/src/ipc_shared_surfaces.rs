use facets_runtime::{
    space_operational_stream_id, FacetsRuntime, OperationalEventSchedule, OperationalItemKind,
    OperationalMutation, OperationalMutationFailure, OperationalMutationOutcome,
    OperationalMutationRefusal, OperationalRecords, OperationalTaskDue, OperationalTaskState,
    RuntimeStoreAccessError, SpaceAssignees, SpaceSyncGrant,
};
use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{unix_ms_to_iso, CaptureEditableKindDto, CaptureTaskDueDto, SpaceRefusalReasonDto};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalSurfaceCommandStatusDto {
    Applied,
    AppliedNoop,
    Replayed,
    Refused,
    Denied,
    Unavailable,
}

impl SpaceOperationalSurfaceCommandStatusDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::AppliedNoop => "applied-noop",
            Self::Replayed => "replayed",
            Self::Refused => "refused",
            Self::Denied => "denied",
            Self::Unavailable => "unavailable",
        }
    }

    pub const fn applied(self) -> bool {
        matches!(self, Self::Applied | Self::AppliedNoop | Self::Replayed)
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalMutationRefusalDto {
    InvalidMutation,
    FieldTooLong,
    EntityIdConflict,
    EntityOutOfScope,
    TimeHasPassed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalEventScheduleDto {
    At {
        start_at: String,
        end_at: Option<String>,
        timezone: Option<String>,
    },
    Date {
        start_date: String,
        end_date: String,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalTaskStateDto {
    Todo,
    Done,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalTaskStatusDto {
    pub status: SpaceOperationalTaskStateDto,
    pub completed_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalAssigneeDto {
    pub member_id: String,
    pub name: String,
    pub is_me: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalTaskDto {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub status: SpaceOperationalTaskStatusDto,
    pub priority: Option<String>,
    pub due: Option<CaptureTaskDueDto>,
    pub updated_at: String,
    pub assignees: Vec<SpaceOperationalAssigneeDto>,
    pub for_me: bool,
    #[cfg_attr(
        feature = "specta-types",
        specta(type = specta_typescript::Unknown)
    )]
    pub recurrence: Value,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalEventDto {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub schedule: SpaceOperationalEventScheduleDto,
    pub location: Option<String>,
    pub updated_at: String,
    pub assignees: Vec<SpaceOperationalAssigneeDto>,
    pub for_me: bool,
    #[cfg_attr(
        feature = "specta-types",
        specta(type = specta_typescript::Unknown)
    )]
    pub recurrence: Value,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalReminderScheduleDto {
    pub remind_at: String,
    pub channels: Vec<String>,
    pub snoozed_until: Option<String>,
    #[cfg_attr(
        feature = "specta-types",
        specta(type = specta_typescript::Unknown)
    )]
    pub recurrence: Value,
    pub schedule_generation: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalReminderLifecycleDto {
    pub fired_at: Option<String>,
    pub dismissed_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalReminderDto {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub schedule: SpaceOperationalReminderScheduleDto,
    pub lifecycle: SpaceOperationalReminderLifecycleDto,
    pub location: Option<String>,
    pub updated_at: String,
    pub assignees: Vec<SpaceOperationalAssigneeDto>,
    pub for_me: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalRecordsDto {
    pub tasks: Vec<SpaceOperationalTaskDto>,
    pub events: Vec<SpaceOperationalEventDto>,
    pub reminders: Vec<SpaceOperationalReminderDto>,
    pub schema_version: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceOperationalSurfacesRequestDto {
    pub space_ids: Vec<facets_sync::SpaceId>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalSurfaceDto {
    pub space_id: SpaceId,
    pub stream_id: String,
    pub accepted_epoch: Option<u64>,
    pub grant_epoch: Option<u64>,
    pub records: Option<SpaceOperationalRecordsDto>,
    pub version: Option<String>,
    pub updated_at: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceOperationalSurfacesResponseDto {
    pub surfaces: Vec<SpaceOperationalSurfaceDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalMutationDto {
    CreateTask {
        #[serde(default)]
        item_id: Option<String>,
        source_project_id: Option<String>,
        title: String,
        priority: Option<String>,
        due: Option<CaptureTaskDueDto>,
        #[serde(default)]
        recurrence_json: Option<String>,
        #[serde(default)]
        assignee_member_ids: Vec<String>,
    },
    CompleteTask {
        item_id: String,
        source_project_id: Option<String>,
        #[serde(default)]
        occurrence: Option<String>,
    },
    ReopenTask {
        item_id: String,
        source_project_id: Option<String>,
    },
    RescheduleTask {
        item_id: String,
        source_project_id: Option<String>,
        at: String,
        #[serde(default)]
        occurrence: Option<String>,
    },
    DeleteTask {
        item_id: String,
        source_project_id: Option<String>,
        #[serde(default)]
        occurrence: Option<String>,
    },
    CreateEvent {
        #[serde(default)]
        item_id: Option<String>,
        source_project_id: Option<String>,
        title: String,
        schedule: SpaceOperationalEventScheduleDto,
        #[serde(default)]
        recurrence_json: Option<String>,
        location: Option<String>,
        #[serde(default)]
        assignee_member_ids: Vec<String>,
    },
    DeleteEvent {
        item_id: String,
        source_project_id: Option<String>,
        #[serde(default)]
        occurrence: Option<String>,
    },
    CreateReminder {
        #[serde(default)]
        reminder_id: Option<String>,
        source_project_id: Option<String>,
        title: String,
        remind_at: String,
        recurrence_json: Option<String>,
        location: Option<String>,
        #[serde(default)]
        schedule_generation: Option<String>,
        #[serde(default)]
        assignee_member_ids: Vec<String>,
    },
    DismissReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        #[serde(default)]
        occurrence: Option<String>,
    },
    SnoozeReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        until: ReminderSnoozeDto,
        #[serde(default)]
        occurrence: Option<String>,
    },
    DeleteReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        #[serde(default)]
        occurrence: Option<String>,
    },
    Assign {
        item_kind: CaptureEditableKindDto,
        item_id: String,
        source_project_id: Option<String>,
        assignee_member_ids: Vec<String>,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ReminderSnoozeDto {
    InFifteenMinutes,
    InAnHour,
    Tomorrow { device_time_zone: String },
    At { at: String },
}

impl ReminderSnoozeDto {
    fn until(self, runtime: &FacetsRuntime) -> Result<String, SpaceOperationalMutationRefusalDto> {
        use chrono::TimeZone as _;
        let now: chrono::DateTime<chrono::Utc> = facets_clock_entropy::wall_now().into();
        let until = match self {
            Self::At { at } => {
                let passed = runtime
                    .background()
                    .schedule_instant(&at)
                    .is_ok_and(|until| until <= now);
                return if passed {
                    Err(SpaceOperationalMutationRefusalDto::TimeHasPassed)
                } else {
                    Ok(at)
                };
            }
            Self::InFifteenMinutes => now + chrono::Duration::minutes(15),
            Self::InAnHour => now + chrono::Duration::hours(1),
            Self::Tomorrow { device_time_zone } => {
                let zone = runtime
                    .query_account_settings()
                    .map_or(device_time_zone.clone(), |settings| {
                        settings.effective_time_zone(&device_time_zone)
                    })
                    .parse::<chrono_tz::Tz>()
                    .unwrap_or(chrono_tz::UTC);
                let local = now.with_timezone(&zone).naive_local() + chrono::Duration::days(1);
                zone.from_local_datetime(&local)
                    .earliest()
                    .map_or(now + chrono::Duration::days(1), |at| {
                        at.with_timezone(&chrono::Utc)
                    })
            }
        };
        Ok(until.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ApplySpaceOperationalMutationRequestDto {
    pub space_id: SpaceId,
    pub client_mutation_id: String,
    pub mutation: SpaceOperationalMutationDto,
    #[serde(default)]
    pub authored_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalSurfaceMutationResultDto {
    pub space_id: SpaceId,
    pub stream_id: String,
    pub accepted_epoch: Option<u64>,
    pub grant_epoch: Option<u64>,
    pub status: SpaceOperationalSurfaceCommandStatusDto,
    pub version: Option<String>,
    pub updated_at: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub refusal: Option<SpaceOperationalMutationRefusalDto>,
    pub surface: Option<SpaceOperationalSurfaceDto>,
}

impl SpaceOperationalMutationDto {
    fn into_operational(
        self,
        runtime: &FacetsRuntime,
        space_id: &SpaceId,
        client_mutation_id: &str,
    ) -> Result<OperationalMutation, SpaceOperationalMutationRefusalDto> {
        let derived = |kind: &str, source_project_id: &Option<String>| {
            facets_runtime::operational_entity_id_for_client_mutation(
                kind,
                space_id.as_str(),
                source_project_id.as_deref(),
                client_mutation_id,
            )
        };
        Ok(match self {
            Self::CreateTask {
                item_id,
                source_project_id,
                title,
                priority,
                due,
                recurrence_json,
                assignee_member_ids,
            } => OperationalMutation::CreateTask {
                assignee_ids: assignee_accounts(runtime, space_id, &assignee_member_ids)?,
                item_id: item_id.unwrap_or_else(|| derived("task", &source_project_id)),
                source_project_id,
                title,
                priority,
                due: due.map(|due| match due {
                    CaptureTaskDueDto::At { at } => OperationalTaskDue::At { at },
                    CaptureTaskDueDto::Date { date } => OperationalTaskDue::Date { date },
                }),
                recurrence_json,
            },
            Self::CompleteTask {
                item_id,
                source_project_id,
                occurrence,
            } => OperationalMutation::CompleteTask {
                item_id,
                source_project_id,
                occurrence,
            },
            Self::ReopenTask {
                item_id,
                source_project_id,
            } => OperationalMutation::ReopenTask {
                item_id,
                source_project_id,
            },
            Self::RescheduleTask {
                item_id,
                source_project_id,
                at,
                occurrence,
            } => OperationalMutation::RescheduleTask {
                item_id,
                source_project_id,
                at,
                occurrence,
            },
            Self::DeleteTask {
                item_id,
                source_project_id,
                occurrence,
            } => OperationalMutation::DeleteTask {
                item_id,
                source_project_id,
                occurrence,
            },
            Self::CreateEvent {
                item_id,
                source_project_id,
                title,
                schedule,
                recurrence_json,
                location,
                assignee_member_ids,
            } => OperationalMutation::CreateEvent {
                assignee_ids: assignee_accounts(runtime, space_id, &assignee_member_ids)?,
                item_id: item_id.unwrap_or_else(|| derived("event", &source_project_id)),
                source_project_id,
                title,
                schedule: match schedule {
                    SpaceOperationalEventScheduleDto::At {
                        start_at,
                        end_at,
                        timezone,
                    } => OperationalEventSchedule::At {
                        start_at,
                        end_at,
                        timezone,
                    },
                    SpaceOperationalEventScheduleDto::Date {
                        start_date,
                        end_date,
                    } => OperationalEventSchedule::Date {
                        start_date,
                        end_date,
                    },
                },
                recurrence_json,
                location,
            },
            Self::DeleteEvent {
                item_id,
                source_project_id,
                occurrence,
            } => OperationalMutation::DeleteEvent {
                item_id,
                source_project_id,
                occurrence,
            },
            Self::CreateReminder {
                reminder_id,
                source_project_id,
                title,
                remind_at,
                recurrence_json,
                location,
                schedule_generation,
                assignee_member_ids,
            } => {
                let reminder_id =
                    reminder_id.unwrap_or_else(|| derived("reminder", &source_project_id));
                OperationalMutation::CreateReminder {
                    assignee_ids: assignee_accounts(runtime, space_id, &assignee_member_ids)?,
                    schedule_generation: schedule_generation
                        .unwrap_or_else(|| format!("schedule:{reminder_id}:{remind_at}")),
                    reminder_id,
                    source_project_id,
                    title,
                    remind_at,
                    recurrence_json,
                    location,
                }
            }
            Self::DismissReminder {
                reminder_id,
                source_project_id,
                occurrence,
            } => OperationalMutation::DismissReminder {
                reminder_id,
                source_project_id,
                occurrence,
            },
            Self::SnoozeReminder {
                reminder_id,
                source_project_id,
                until,
                occurrence,
            } => OperationalMutation::SnoozeReminder {
                reminder_id,
                source_project_id,
                until: until.until(runtime)?,
                occurrence,
            },
            Self::DeleteReminder {
                reminder_id,
                source_project_id,
                occurrence,
            } => OperationalMutation::DeleteReminder {
                occurrence,
                reminder_id,
                source_project_id,
            },
            Self::Assign {
                item_kind,
                item_id,
                source_project_id,
                assignee_member_ids,
            } => OperationalMutation::Assign {
                kind: match item_kind {
                    CaptureEditableKindDto::Task => OperationalItemKind::Task,
                    CaptureEditableKindDto::CalendarEvent => OperationalItemKind::Event,
                    CaptureEditableKindDto::Reminder => OperationalItemKind::Reminder,
                    CaptureEditableKindDto::Thought => {
                        return Err(SpaceOperationalMutationRefusalDto::InvalidMutation)
                    }
                },
                item_id,
                source_project_id,
                assignee_ids: assignee_accounts(runtime, space_id, &assignee_member_ids)?,
            },
        })
    }
}

pub(crate) fn assignee_accounts(
    runtime: &FacetsRuntime,
    space_id: &SpaceId,
    member_ids: &[String],
) -> Result<Vec<String>, SpaceOperationalMutationRefusalDto> {
    if member_ids.is_empty() {
        return Ok(vec![]);
    }
    runtime
        .space_assignees_or_nobody(space_id)
        .accounts(member_ids)
        .ok_or(SpaceOperationalMutationRefusalDto::EntityOutOfScope)
}

fn assignee_dtos(
    assignees: &SpaceAssignees,
    ids: &[String],
) -> (Vec<SpaceOperationalAssigneeDto>, bool) {
    (
        ids.iter()
            .filter_map(|account| assignees.member(account))
            .map(|member| SpaceOperationalAssigneeDto {
                member_id: member.member_id.clone(),
                name: member.name.clone(),
                is_me: member.is_me,
            })
            .collect(),
        assignees.alerts_me(ids),
    )
}

impl SpaceOperationalRecordsDto {
    fn new(records: OperationalRecords, roster: &SpaceAssignees) -> Self {
        Self {
            tasks: records
                .tasks
                .into_iter()
                .map(|task| {
                    let (assignees, for_me) = assignee_dtos(roster, &task.assignee_ids);
                    SpaceOperationalTaskDto {
                        assignees,
                        for_me,
                        id: task.id,
                        source_project_id: task.source_project_id,
                        title: task.title,
                        status: SpaceOperationalTaskStatusDto {
                            status: match task.status.status {
                                OperationalTaskState::Todo => SpaceOperationalTaskStateDto::Todo,
                                OperationalTaskState::Done => SpaceOperationalTaskStateDto::Done,
                            },
                            completed_at: task.status.completed_at,
                        },
                        priority: task.priority,
                        due: task.due.map(|due| match due {
                            OperationalTaskDue::At { at } => CaptureTaskDueDto::At { at },
                            OperationalTaskDue::Date { date } => CaptureTaskDueDto::Date { date },
                        }),
                        updated_at: task.updated_at,
                        recurrence: task.recurrence,
                    }
                })
                .collect(),
            events: records
                .events
                .into_iter()
                .map(|event| {
                    let (assignees, for_me) = assignee_dtos(roster, &event.assignee_ids);
                    SpaceOperationalEventDto {
                        assignees,
                        for_me,
                        id: event.id,
                        source_project_id: event.source_project_id,
                        title: event.title,
                        schedule: match event.schedule {
                            OperationalEventSchedule::At {
                                start_at,
                                end_at,
                                timezone,
                            } => SpaceOperationalEventScheduleDto::At {
                                start_at,
                                end_at,
                                timezone,
                            },
                            OperationalEventSchedule::Date {
                                start_date,
                                end_date,
                            } => SpaceOperationalEventScheduleDto::Date {
                                start_date,
                                end_date,
                            },
                        },
                        location: event.location,
                        updated_at: event.updated_at,
                        recurrence: event.recurrence,
                    }
                })
                .collect(),
            reminders: records
                .reminders
                .into_iter()
                .map(|reminder| {
                    let (assignees, for_me) = assignee_dtos(roster, &reminder.assignee_ids);
                    SpaceOperationalReminderDto {
                        assignees,
                        for_me,
                        id: reminder.id,
                        source_project_id: reminder.source_project_id,
                        title: reminder.title,
                        schedule: SpaceOperationalReminderScheduleDto {
                            remind_at: reminder.schedule.remind_at,
                            channels: reminder.schedule.channels,
                            snoozed_until: reminder.schedule.snoozed_until,
                            recurrence: reminder.schedule.recurrence,
                            schedule_generation: reminder.schedule.schedule_generation,
                        },
                        lifecycle: SpaceOperationalReminderLifecycleDto {
                            fired_at: reminder.lifecycle.fired_at,
                            dismissed_at: reminder.lifecycle.dismissed_at,
                        },
                        location: reminder.location,
                        updated_at: reminder.updated_at,
                    }
                })
                .collect(),
            schema_version: records.schema_version,
        }
    }
}

pub fn load_space_operational_surfaces(
    runtime: &FacetsRuntime,
    request: QuerySpaceOperationalSurfacesRequestDto,
) -> QuerySpaceOperationalSurfacesResponseDto {
    QuerySpaceOperationalSurfacesResponseDto {
        surfaces: request
            .space_ids
            .into_iter()
            .map(|space_id| load_space_operational_surface(runtime, space_id))
            .collect(),
    }
}

pub fn apply_space_operational_mutation(
    runtime: &FacetsRuntime,
    request: ApplySpaceOperationalMutationRequestDto,
) -> SpaceOperationalSurfaceMutationResultDto {
    apply_space_operational_mutation_with_authority(runtime, request, None)
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ReminderAlertActionRequestDto {
    pub space_id: SpaceId,
    pub reminder_id: String,
    pub occurrence: String,
    pub action: ReminderAlertActionDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ReminderAlertActionDto {
    Done,
    Snooze { until: ReminderSnoozeDto },
}

pub fn apply_reminder_alert_action(
    runtime: &FacetsRuntime,
    request: ReminderAlertActionRequestDto,
) -> SpaceOperationalSurfaceMutationResultDto {
    use facets_runtime::AlertKind;
    let ReminderAlertActionRequestDto {
        space_id,
        reminder_id,
        occurrence: occurrence_text,
        action,
    } = request;
    let records = load_space_operational_surface(runtime, space_id.clone()).records;
    let (kind, item_id) = AlertKind::of(&reminder_id);
    let item_id = item_id.to_owned();
    let source_project_id = records.and_then(|records| match kind {
        AlertKind::Task => records
            .tasks
            .into_iter()
            .find(|task| task.id == item_id)
            .and_then(|task| task.source_project_id),
        AlertKind::Reminder => records
            .reminders
            .into_iter()
            .find(|reminder| reminder.id == item_id)
            .and_then(|reminder| reminder.source_project_id),
        AlertKind::Event => None,
    });
    let occurrence = (!occurrence_text.is_empty()).then(|| occurrence_text.clone());
    let (choice, mutation) = match (action, kind) {
        (ReminderAlertActionDto::Snooze { until }, AlertKind::Task | AlertKind::Event) => {
            return match until.until(runtime) {
                Err(refusal) => refused_change(space_id, refusal),
                Ok(at) => {
                    match runtime
                        .background()
                        .background_snooze_alert(&space_id, &reminder_id, &at)
                    {
                        Ok(true) => {
                            let mut result = unavailable_mutation_result(
                                space_id,
                                None,
                                SpaceRefusalReasonDto::Unavailable,
                            );
                            result.status = SpaceOperationalSurfaceCommandStatusDto::Applied;
                            result.unavailable_reason = None;
                            result
                        }
                        Ok(false) => refused_change(
                            space_id,
                            SpaceOperationalMutationRefusalDto::EntityOutOfScope,
                        ),
                        Err(denial) => unavailable_mutation_result(
                            space_id,
                            None,
                            crate::errors::sync_gate_refusal_space_authority_refusal(
                                runtime,
                                &facets_runtime::SyncGateRefusal::from(denial),
                            )
                            .reason(),
                        ),
                    }
                }
            };
        }
        (ReminderAlertActionDto::Done, AlertKind::Event) => {
            return refused_change(
                space_id,
                SpaceOperationalMutationRefusalDto::InvalidMutation,
            )
        }
        (ReminderAlertActionDto::Done, AlertKind::Task) => (
            "done",
            SpaceOperationalMutationDto::CompleteTask {
                item_id,
                source_project_id,
                occurrence,
            },
        ),
        (ReminderAlertActionDto::Done, AlertKind::Reminder) => (
            "done",
            SpaceOperationalMutationDto::DismissReminder {
                reminder_id: item_id,
                source_project_id,
                occurrence,
            },
        ),
        (ReminderAlertActionDto::Snooze { until }, AlertKind::Reminder) => (
            match until {
                ReminderSnoozeDto::InFifteenMinutes => "in-fifteen-minutes",
                ReminderSnoozeDto::InAnHour => "in-an-hour",
                ReminderSnoozeDto::Tomorrow { .. } => "tomorrow",
                ReminderSnoozeDto::At { .. } => "at",
            },
            SpaceOperationalMutationDto::SnoozeReminder {
                reminder_id: item_id,
                source_project_id,
                until,
                occurrence,
            },
        ),
    };
    apply_space_operational_mutation(
        runtime,
        ApplySpaceOperationalMutationRequestDto {
            space_id,
            client_mutation_id: format!("reminder-alert:{reminder_id}:{occurrence_text}:{choice}"),
            mutation,
            authored_at: None,
        },
    )
}

fn refused_change(
    space_id: SpaceId,
    refusal: SpaceOperationalMutationRefusalDto,
) -> SpaceOperationalSurfaceMutationResultDto {
    let mut result =
        unavailable_mutation_result(space_id, None, SpaceRefusalReasonDto::Unavailable);
    result.status = SpaceOperationalSurfaceCommandStatusDto::Refused;
    (result.unavailable_reason, result.refusal) = (None, Some(refusal));
    result
}

pub fn apply_space_operational_mutation_for_local_bridge(
    runtime: &FacetsRuntime,
    request: ApplySpaceOperationalMutationRequestDto,
    expected_authority_fingerprint: &str,
) -> SpaceOperationalSurfaceMutationResultDto {
    apply_space_operational_mutation_with_authority(
        runtime,
        request,
        Some(expected_authority_fingerprint),
    )
}

fn apply_space_operational_mutation_with_authority(
    runtime: &FacetsRuntime,
    request: ApplySpaceOperationalMutationRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> SpaceOperationalSurfaceMutationResultDto {
    let ApplySpaceOperationalMutationRequestDto {
        space_id,
        client_mutation_id,
        mutation,
        authored_at,
    } = request;
    let dispatch_authority = match expected_authority_fingerprint {
        Some(expected) => match runtime
            .runtime_authority()
            .pin_local_bridge_dispatch_authority(expected)
        {
            Ok(guard) => Some(guard),
            Err(report) => {
                return unavailable_mutation_result(
                    space_id,
                    None,
                    local_bridge_reservation_refusal(&report),
                )
            }
        },
        None => None,
    };
    let mutation = match mutation.into_operational(runtime, &space_id, &client_mutation_id) {
        Ok(mutation) => mutation,
        Err(refusal) => return refused_change(space_id, refusal),
    };
    let apply = || {
        apply_operational_mutation_to_space(
            runtime,
            space_id,
            &client_mutation_id,
            authored_at.as_deref(),
            &mutation,
        )
    };
    let mut result = match dispatch_authority {
        Some(authority) => authority.with_current_authority(apply),
        None => apply(),
    };
    if result.status.applied() {
        result.surface = Some(load_space_operational_surface(
            runtime,
            result.space_id.clone(),
        ));
    }
    result
}

pub(crate) fn apply_operational_mutation_to_space(
    runtime: &FacetsRuntime,
    space_id: SpaceId,
    client_mutation_id: &str,
    authored_at: Option<&str>,
    mutation: &OperationalMutation,
) -> SpaceOperationalSurfaceMutationResultDto {
    let authority = match runtime.current_local_surface_grant(&space_id) {
        Ok(authority) => authority,
        Err(error) => {
            return refused_mutation_result(
                space_id,
                None,
                crate::errors::space_authority_refusal(runtime, &error),
            )
        }
    };
    let (status, stored) = match runtime.apply_space_operational_mutation(
        &space_id,
        client_mutation_id,
        authored_at,
        mutation,
    ) {
        Ok(OperationalMutationOutcome::Applied(stored)) => (
            SpaceOperationalSurfaceCommandStatusDto::Applied,
            Some(stored),
        ),
        Ok(OperationalMutationOutcome::Replayed(stored)) => (
            SpaceOperationalSurfaceCommandStatusDto::Replayed,
            Some(stored),
        ),
        Ok(OperationalMutationOutcome::AppliedNoop) => {
            (SpaceOperationalSurfaceCommandStatusDto::AppliedNoop, None)
        }
        Err(OperationalMutationFailure::Refused(refusal)) => {
            let refusal = match refusal {
                OperationalMutationRefusal::InvalidMutation => {
                    SpaceOperationalMutationRefusalDto::InvalidMutation
                }
                OperationalMutationRefusal::FieldTooLong => {
                    SpaceOperationalMutationRefusalDto::FieldTooLong
                }
                OperationalMutationRefusal::EntityIdConflict => {
                    SpaceOperationalMutationRefusalDto::EntityIdConflict
                }
                OperationalMutationRefusal::EntityOutOfScope => {
                    SpaceOperationalMutationRefusalDto::EntityOutOfScope
                }
                OperationalMutationRefusal::StateUnreadable => {
                    return unavailable_mutation_result(
                        space_id,
                        Some(&authority),
                        SpaceRefusalReasonDto::Unavailable,
                    )
                }
            };
            return SpaceOperationalSurfaceMutationResultDto {
                stream_id: space_operational_stream_id(&space_id),
                space_id,
                accepted_epoch: Some(authority.accepted_epoch),
                grant_epoch: Some(authority.grant_epoch),
                status: SpaceOperationalSurfaceCommandStatusDto::Refused,
                version: None,
                updated_at: None,
                unavailable_reason: None,
                refusal: Some(refusal),
                surface: None,
            };
        }
        Err(OperationalMutationFailure::Store(error)) => {
            return refused_mutation_result(
                space_id,
                Some(&authority),
                operational_stream_refusal(runtime, &error),
            )
        }
    };
    SpaceOperationalSurfaceMutationResultDto {
        stream_id: space_operational_stream_id(&space_id),
        accepted_epoch: Some(authority.accepted_epoch),
        grant_epoch: Some(authority.grant_epoch),
        status,
        version: stored.as_ref().map(|stored| stored.sequence.to_string()),
        updated_at: stored
            .as_ref()
            .map(|stored| unix_ms_to_iso(stored.stored_at_unix_ms)),
        unavailable_reason: None,
        refusal: None,
        surface: None,
        space_id,
    }
}

fn load_space_operational_surface(
    runtime: &FacetsRuntime,
    space_id: facets_sync::SpaceId,
) -> SpaceOperationalSurfaceDto {
    let read_grant = match runtime.current_local_space_read_grant(&space_id) {
        Ok(authority) => authority,
        Err(error) => {
            let reason = crate::errors::space_authority_refusal(runtime, &error).reason();
            return unavailable_surface(space_id, None, reason);
        }
    };
    let authority = &read_grant.grant;
    let stream_id = space_operational_stream_id(&space_id);
    let composed = match runtime.load_local_composed_ydoc_state(
        &space_id,
        &facets_sync::ScopeId::for_space(&space_id),
        &stream_id,
        None,
    ) {
        Ok(composed) => composed,
        Err(error) => {
            let reason = operational_stream_refusal(runtime, &error).reason();
            return unavailable_surface(space_id, Some(authority), reason);
        }
    };
    let roster = runtime.space_assignees_or_nobody(&space_id);
    SpaceOperationalSurfaceDto {
        space_id,
        stream_id,
        accepted_epoch: Some(authority.accepted_epoch),
        grant_epoch: Some(authority.grant_epoch),
        records: Some(SpaceOperationalRecordsDto::new(
            roster.project(composed.state.as_deref()),
            &roster,
        )),
        version: composed
            .latest_sequence
            .map(|sequence| sequence.to_string()),
        updated_at: composed.latest_stored_at_unix_ms.map(unix_ms_to_iso),
        unavailable_reason: None,
    }
}

fn unavailable_surface(
    space_id: facets_sync::SpaceId,
    authority: Option<&SpaceSyncGrant>,
    reason: SpaceRefusalReasonDto,
) -> SpaceOperationalSurfaceDto {
    let stream_id = space_operational_stream_id(&space_id);
    SpaceOperationalSurfaceDto {
        space_id,
        stream_id,
        accepted_epoch: authority.map(|authority| authority.accepted_epoch),
        grant_epoch: authority.map(|authority| authority.grant_epoch),
        records: None,
        version: None,
        updated_at: None,
        unavailable_reason: Some(reason),
    }
}

pub fn space_operational_mutation_unavailable(
    space_id: SpaceId,
) -> SpaceOperationalSurfaceMutationResultDto {
    unavailable_mutation_result(space_id, None, SpaceRefusalReasonDto::Unavailable)
}

fn unavailable_mutation_result(
    space_id: SpaceId,
    authority: Option<&SpaceSyncGrant>,
    reason: SpaceRefusalReasonDto,
) -> SpaceOperationalSurfaceMutationResultDto {
    let stream_id = space_operational_stream_id(&space_id);
    SpaceOperationalSurfaceMutationResultDto {
        space_id,
        stream_id,
        accepted_epoch: authority.map(|authority| authority.accepted_epoch),
        grant_epoch: authority.map(|authority| authority.grant_epoch),
        status: SpaceOperationalSurfaceCommandStatusDto::Unavailable,
        version: None,
        updated_at: None,
        unavailable_reason: Some(reason),
        refusal: None,
        surface: None,
    }
}

fn denied_mutation_result(
    space_id: SpaceId,
    reason: SpaceRefusalReasonDto,
) -> SpaceOperationalSurfaceMutationResultDto {
    let mut result = unavailable_mutation_result(space_id, None, reason);
    result.status = SpaceOperationalSurfaceCommandStatusDto::Denied;
    result
}

fn refused_mutation_result(
    space_id: SpaceId,
    authority: Option<&SpaceSyncGrant>,
    refusal: crate::errors::SpaceAuthorityRefusal,
) -> SpaceOperationalSurfaceMutationResultDto {
    match refusal {
        crate::errors::SpaceAuthorityRefusal::Denied(reason) => {
            denied_mutation_result(space_id, reason)
        }
        crate::errors::SpaceAuthorityRefusal::Unavailable(reason) => {
            unavailable_mutation_result(space_id, authority, reason)
        }
    }
}

fn local_bridge_reservation_refusal(
    report: &facets_runtime::RuntimeCommandReport,
) -> SpaceRefusalReasonDto {
    if report.reason == Some(facets_runtime::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE) {
        SpaceRefusalReasonDto::CliGrantStale
    } else {
        SpaceRefusalReasonDto::AuthorityTransitionInProgress
    }
}

fn operational_stream_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    error: &RuntimeStoreAccessError,
) -> crate::errors::SpaceAuthorityRefusal {
    match error {
        RuntimeStoreAccessError::SyncGateFailed {
            reason: facets_runtime::SyncGateRefusal::SpaceGrantMismatch,
            ..
        } => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "local-bridge-dispatch",
                    facets_runtime::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
            crate::errors::SpaceAuthorityRefusal::Unavailable(
                SpaceRefusalReasonDto::OperationalStreamNotEnrolled,
            )
        }
        _ => crate::errors::space_authority_refusal(runtime, error),
    }
}
