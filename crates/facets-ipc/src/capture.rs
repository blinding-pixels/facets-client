use crate::{CapturePreviewUnavailableReasonDto, HostRefusalReason, SpaceRefusalReasonDto};
use facets_capture_parser::{
    preview_event_schedule, preview_moment_utc_instant, preview_reminder_trigger_utc_instant,
    preview_task_due, CaptureEventSchedule, CaptureParser, CaptureParserError,
    CapturePreviewCalendarEventDraft, CapturePreviewRecurrenceException,
    CapturePreviewReminderDraft, CapturePreviewRequest, CapturePreviewResult,
    CapturePreviewTaskDraft, CapturePreviewWarning, CaptureScheduleError, CaptureTaskDue,
    PreviewMoment, PreviewSchedule,
};
use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::ShellStateMutationEnvelopeDto;

const CAPTURE_PREVIEW_WARNING_CODE: &str = "capture-preview-warning";
const INTENT_AMBIGUOUS_WARNING_CODE: &str = "intent_ambiguous";

pub struct CapturePreviewHost {
    resource_root: PathBuf,
    parser: OnceLock<Result<CaptureParser, CaptureParserError>>,
}

impl CapturePreviewHost {
    pub fn new(resource_root: impl Into<PathBuf>) -> Self {
        Self {
            resource_root: resource_root.into(),
            parser: OnceLock::new(),
        }
    }

    pub fn unavailable() -> Self {
        Self {
            resource_root: PathBuf::new(),
            parser: OnceLock::from(Err(CaptureParserError::NotWired)),
        }
    }

    pub fn warm_up(&self) {
        if let Ok(parser) = self.parser() {
            let _ = parser.warm_up();
        }
    }

    fn parser(&self) -> &Result<CaptureParser, CaptureParserError> {
        self.parser
            .get_or_init(|| CaptureParser::new(&self.resource_root))
    }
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
pub enum CaptureSurfaceScopeDto {
    Home {
        label: String,
    },
    Space {
        label: String,
        space_id: SpaceId,
    },
    Project {
        label: String,
        space_id: SpaceId,
        project_id: String,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureSubmitRequestDto {
    pub client_mutation_id: String,
    pub source_text: String,
    pub draft: CaptureEditableDraftDto,
    #[serde(default)]
    pub now_iso: Option<String>,
    pub timezone: String,
    #[serde(default)]
    pub locale: Option<String>,
    pub scope: CaptureSurfaceScopeDto,
    #[serde(default)]
    pub capture_apply_capability: Option<String>,
    #[serde(default)]
    pub assignee_member_ids: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureRecurrenceDto {
    pub rrule: Option<String>,
    pub timezone: String,
    pub label: String,
    pub exdates: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureEditableDraftDto {
    Task {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        due: Option<CaptureTaskDueDto>,
        due_date_text: Option<String>,
        due_time_text: Option<String>,
        priority: Option<CaptureTaskPriorityDto>,
    },
    CalendarEvent {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        schedule: Option<CaptureEventScheduleDto>,
        date_text: Option<String>,
        time_text: Option<String>,
        end_time_text: Option<String>,
        duration_minutes: Option<u32>,
        location: Option<String>,
    },
    Reminder {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        remind_at: Option<String>,
        remind_at_text: Option<String>,
        location: Option<String>,
    },
    Thought {
        text: String,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureResolvableDraftDto {
    Task {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        due: Option<CaptureTaskDueDto>,
        due_date_text: Option<String>,
        due_time_text: Option<String>,
        priority: Option<CaptureTaskPriorityDto>,
    },
    CalendarEvent {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        schedule: Option<CaptureEventScheduleDto>,
        date_text: Option<String>,
        time_text: Option<String>,
        end_time_text: Option<String>,
        duration_minutes: Option<u32>,
        location: Option<String>,
    },
    Reminder {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        remind_at: Option<String>,
        remind_at_text: Option<String>,
        location: Option<String>,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureSubmitResponseDto {
    pub status: CaptureSubmitStatusDto,
    pub kind: Option<CaptureEditableKindDto>,
    pub message: String,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub shell_state: Option<ShellStateMutationEnvelopeDto>,
    #[serde(skip_serializing)]
    pub diagnostic_reason: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureResolveRequestDto {
    pub source_text: String,
    pub draft: CaptureResolvableDraftDto,
    #[serde(default)]
    pub now_iso: Option<String>,
    pub timezone: String,
    pub scope: CaptureSurfaceScopeDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ResolvedCaptureDraftDto {
    Task {
        title: String,
        due: Option<CaptureTaskDueDto>,
        priority: Option<String>,
    },
    CalendarEvent {
        title: String,
        schedule: CaptureEventScheduleDto,
        timezone: String,
        location: Option<String>,
    },
    Reminder {
        title: String,
        remind_at: String,
        location: Option<String>,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureTaskDueDto {
    At { at: String },
    Date { date: String },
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
pub enum CaptureEventScheduleDto {
    At {
        start_at: String,
        end_at: Option<String>,
    },
    Date {
        start_date: String,
        end_date: String,
    },
}

impl From<CaptureEventSchedule> for CaptureEventScheduleDto {
    fn from(schedule: CaptureEventSchedule) -> Self {
        match schedule {
            CaptureEventSchedule::At { start_at, end_at } => Self::At { start_at, end_at },
            CaptureEventSchedule::Date {
                start_date,
                end_date,
            } => Self::Date {
                start_date,
                end_date,
            },
        }
    }
}

impl From<CaptureTaskDue> for CaptureTaskDueDto {
    fn from(due: CaptureTaskDue) -> Self {
        match due {
            CaptureTaskDue::At(at) => Self::At { at },
            CaptureTaskDue::Date(date) => Self::Date { date },
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ResolvedCaptureDto {
    pub recurrence: Option<CaptureRecurrenceDto>,
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub draft: ResolvedCaptureDraftDto,
    pub warnings: Vec<CaptureResolveWarningDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureResolveWarningDto {
    DateNotUnderstood,
    SavedAsTask,
    EndTimeNotUnderstood,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureResolveResponseDto {
    pub status: CaptureResolveStatusDto,
    pub capture: Option<ResolvedCaptureDto>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    #[serde(skip_serializing)]
    pub diagnostic_reason: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecordCaptureSpaceRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CapturePreviewRequestDto {
    pub text: String,
    #[serde(default)]
    pub now_iso: Option<String>,
    pub timezone: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub known_assignees: Option<Vec<String>>,
    #[serde(default)]
    pub scope: Option<CaptureSurfaceScopeDto>,
    #[serde(default)]
    pub picked_time_at: Option<String>,
    #[serde(default)]
    pub picked_end_time_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureEditableKindDto {
    Task,
    CalendarEvent,
    Reminder,
    Thought,
}

impl CaptureEditableKindDto {
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        match value {
            "task" => Some(Self::Task),
            "calendar-event" => Some(Self::CalendarEvent),
            "reminder" => Some(Self::Reminder),
            "thought" => Some(Self::Thought),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureSubmitStatusDto {
    Applied,
    Unavailable,
}

impl CaptureSubmitStatusDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unavailable => "unavailable",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureResolveStatusDto {
    Resolved,
    Unavailable,
}

impl CaptureResolveStatusDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Resolved => "resolved",
            Self::Unavailable => "unavailable",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CapturePreviewWarningSeverityDto {
    Info,
    Warning,
    Error,
}

impl CapturePreviewWarningSeverityDto {
    fn from_wire(value: &str) -> Self {
        match value {
            "info" => Self::Info,
            "error" => Self::Error,
            _ => Self::Warning,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureTaskPriorityDto {
    High,
    Medium,
    Low,
}

impl CaptureTaskPriorityDto {
    fn from_wire(value: &str) -> Option<Self> {
        match value {
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureReminderFrequencyDto {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl CaptureReminderFrequencyDto {
    fn from_wire(value: &str) -> Option<Self> {
        match value {
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            "yearly" => Some(Self::Yearly),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureRecurrenceWeekdayDto {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl CaptureRecurrenceWeekdayDto {
    fn from_wire(value: &str) -> Option<Self> {
        match value {
            "monday" => Some(Self::Monday),
            "tuesday" => Some(Self::Tuesday),
            "wednesday" => Some(Self::Wednesday),
            "thursday" => Some(Self::Thursday),
            "friday" => Some(Self::Friday),
            "saturday" => Some(Self::Saturday),
            "sunday" => Some(Self::Sunday),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureIntentCandidateDto {
    pub kind: CaptureEditableKindDto,
    #[cfg_attr(
        feature = "specta-types",
        specta(type = specta_typescript::Number)
    )]
    pub score: f64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CapturePreviewWarningDto {
    pub code: String,
    pub severity: CapturePreviewWarningSeverityDto,
    pub message: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureRecurrenceExceptionDto {
    pub raw: String,
    pub condition: Option<String>,
    pub action: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureTaskDraftDto {
    pub title: String,
    pub assignees: Vec<String>,
    pub assignee_choices: Vec<CaptureAssigneeChoiceDto>,
    pub project_hint: Option<String>,
    pub tags: Vec<String>,
    pub priority: Option<CaptureTaskPriorityDto>,
    pub status: Option<String>,
    pub due: Option<CaptureTaskDueDto>,
    pub due_date_text: Option<String>,
    pub due_time_text: Option<String>,
    pub duration_text: Option<String>,
    pub recurrence_text: Option<String>,
    pub recurrence_start_text: Option<String>,
    pub recurrence_end_text: Option<String>,
    pub recurrence_exceptions: Vec<CaptureRecurrenceExceptionDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureAssigneeChoiceDto {
    pub typed: String,
    pub matched: bool,
    pub members: Vec<CaptureAssigneeMemberDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureAssigneeMemberDto {
    pub member_id: String,
    pub name: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureReminderRecurrenceDto {
    pub frequency: CaptureReminderFrequencyDto,
    pub interval: u32,
    pub days: Option<Vec<CaptureRecurrenceWeekdayDto>>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureReminderDraftDto {
    pub title: String,
    pub remind_at: Option<String>,
    pub remind_at_text: Option<String>,
    pub recurrence: Option<CaptureReminderRecurrenceDto>,
    pub recurrence_start_text: Option<String>,
    pub recurrence_end_text: Option<String>,
    pub recurrence_exceptions: Vec<CaptureRecurrenceExceptionDto>,
    pub recurrence_window_text: Option<String>,
    pub location: Option<String>,
    pub context_hint: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureCalendarEventDraftDto {
    pub title: Option<String>,
    pub schedule: Option<CaptureEventScheduleDto>,
    pub alert_at: Option<String>,
    pub date_text: Option<String>,
    pub time_text: Option<String>,
    pub end_time_text: Option<String>,
    pub duration_minutes: Option<u32>,
    pub location: Option<String>,
    pub recurrence_text: Option<String>,
    pub recurrence_start_text: Option<String>,
    pub recurrence_end_text: Option<String>,
    pub recurrence_exceptions: Vec<CaptureRecurrenceExceptionDto>,
    pub alert_offset_minutes: Vec<u32>,
    pub attendees: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureThoughtDraftDto {
    pub text: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CaptureEditablePreviewDraftDto {
    Task {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        due: Option<CaptureTaskDueDto>,
        due_date_text: Option<String>,
        due_time_text: Option<String>,
        priority: Option<CaptureTaskPriorityDto>,
    },
    CalendarEvent {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        schedule: Option<CaptureEventScheduleDto>,
        date_text: Option<String>,
        time_text: Option<String>,
        end_time_text: Option<String>,
        duration_minutes: Option<u32>,
        location: Option<String>,
    },
    Reminder {
        title: String,
        #[serde(default)]
        recurrence: Option<CaptureRecurrenceDto>,
        remind_at: Option<String>,
        remind_at_text: Option<String>,
        location: Option<String>,
    },
    Thought {
        text: String,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CapturePreviewResultDto {
    Task {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        task: CaptureTaskDraftDto,
        draft: CaptureEditablePreviewDraftDto,
        warnings: Vec<CapturePreviewWarningDto>,
    },
    CalendarEvent {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        event: CaptureCalendarEventDraftDto,
        draft: CaptureEditablePreviewDraftDto,
        warnings: Vec<CapturePreviewWarningDto>,
    },
    Reminder {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        reminder: CaptureReminderDraftDto,
        draft: CaptureEditablePreviewDraftDto,
        warnings: Vec<CapturePreviewWarningDto>,
    },
    Thought {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        thought: CaptureThoughtDraftDto,
        draft: CaptureEditablePreviewDraftDto,
        warnings: Vec<CapturePreviewWarningDto>,
    },
    Ambiguous {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        warnings: Vec<CapturePreviewWarningDto>,
    },
    Unsupported {
        #[cfg_attr(
            feature = "specta-types",
            specta(type = specta_typescript::Number)
        )]
        confidence: f64,
        candidates: Vec<CaptureIntentCandidateDto>,
        unavailable_reason: CapturePreviewUnavailableReasonDto,
        warnings: Vec<CapturePreviewWarningDto>,
    },
}

fn schedule_failure_recorder(
    runtime: &facets_runtime::FacetsRuntime,
) -> impl Fn(CaptureScheduleError) + '_ {
    let diagnostics = runtime.runtime_diagnostics_recorder();
    move |diagnostic_discard_error| {
        let diagnostic_discard_cause =
            facets_runtime::RuntimeDiagnosticErrorClass::capture_schedule_error_diagnostic_class(
                diagnostic_discard_error,
            );
        diagnostics.record_runtime_local_failure(
            diagnostic_discard_cause.as_str(),
            facets_runtime::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            diagnostic_discard_cause,
            false,
        );
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureEventEndRequestDto {
    pub start_at: String,
    pub end_at: String,
    pub moved_start_at: String,
    pub timezone: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CaptureEventEndDto {
    pub end_at: Option<String>,
}

pub fn event_end_after_start_moves(
    runtime: &facets_runtime::FacetsRuntime,
    request: CaptureEventEndRequestDto,
) -> CaptureEventEndDto {
    let record_schedule_failure = schedule_failure_recorder(runtime);
    let timezone = runtime.query_account_settings().map_or_else(
        |error| {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "local-bridge-dispatch",
                    facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_PROFILE_READ,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
            request.timezone.clone()
        },
        |settings| settings.effective_time_zone(&request.timezone),
    );
    let end_at = facets_capture_parser::end_after_start_moves(
        &request.start_at,
        &request.end_at,
        &request.moved_start_at,
        &timezone,
        &record_schedule_failure,
    )
    .map_or_else(
        |diagnostic_discard_error| {
            record_schedule_failure(diagnostic_discard_error);
            None
        },
        Some,
    );
    CaptureEventEndDto { end_at }
}

pub fn preview_capture_with_account_settings(
    runtime: &facets_runtime::FacetsRuntime,
    host: &CapturePreviewHost,
    mut request: CapturePreviewRequestDto,
) -> CapturePreviewResultDto {
    let record_schedule_failure = schedule_failure_recorder(runtime);
    let members = capture_space_members(runtime, request.scope.as_ref());
    request.known_assignees = Some(
        request
            .known_assignees
            .take()
            .into_iter()
            .flatten()
            .chain(
                members
                    .iter()
                    .flat_map(|member| [member.name.clone(), first_name(&member.name).to_string()]),
            )
            .collect(),
    );
    let mut result = match runtime.query_account_settings() {
        Ok(settings) => {
            request.timezone = settings.effective_time_zone(&request.timezone);
            run_capture_preview(
                host,
                request,
                Some(settings.capture_settings()),
                &record_schedule_failure,
            )
        }
        Err(error) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "local-bridge-dispatch",
                    facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_PROFILE_READ,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
            preview_capture(host, request, &record_schedule_failure)
        }
    };
    if let (CapturePreviewResultDto::Task { task, .. }, false) = (&mut result, members.is_empty()) {
        task.assignee_choices = task
            .assignees
            .iter()
            .chain(
                task.project_hint
                    .iter()
                    .filter(|hint| !hint.starts_with("Project ")),
            )
            .map(|typed| assignee_choice(typed, &members))
            .collect();
    }
    result
}

fn capture_space_members(
    runtime: &facets_runtime::FacetsRuntime,
    scope: Option<&CaptureSurfaceScopeDto>,
) -> Vec<CaptureAssigneeMemberDto> {
    let space_id = match scope {
        Some(
            CaptureSurfaceScopeDto::Space { space_id, .. }
            | CaptureSurfaceScopeDto::Project { space_id, .. },
        ) => Some(space_id.clone()),
        _ => match runtime.shared_surfaces().capture_default_space() {
            Ok(space_id) => space_id,
            Err(unreadable) => {
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "capture-assignees",
                        facets_runtime::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        unreadable.diagnostic_class(),
                        unreadable.diagnostic_retryable(),
                    );
                None
            }
        },
    };
    space_id
        .map(|space_id| runtime.space_assignees_or_nobody(&space_id).members)
        .unwrap_or_default()
        .into_iter()
        .map(|member| CaptureAssigneeMemberDto {
            member_id: member.member_id,
            name: member.name,
        })
        .collect()
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

fn assignee_choice(typed: &str, members: &[CaptureAssigneeMemberDto]) -> CaptureAssigneeChoiceDto {
    let wanted = typed.trim().trim_start_matches('@').to_lowercase();
    let matching: Vec<_> = members
        .iter()
        .filter(|member| {
            member.name.to_lowercase() == wanted
                || first_name(&member.name).to_lowercase() == wanted
        })
        .cloned()
        .collect();
    CaptureAssigneeChoiceDto {
        typed: typed.to_string(),
        matched: matching.len() == 1,
        members: if matching.is_empty() {
            members.to_vec()
        } else {
            matching
        },
    }
}

pub fn preview_capture(
    host: &CapturePreviewHost,
    request: CapturePreviewRequestDto,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> CapturePreviewResultDto {
    run_capture_preview(host, request, None, observe_schedule_failure)
}

fn run_capture_preview(
    host: &CapturePreviewHost,
    request: CapturePreviewRequestDto,
    settings: Option<facets_capture_parser::CaptureSettings>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> CapturePreviewResultDto {
    match host.parser() {
        Ok(parser) => runtime_preview_result_to_dto(
            parser.preview_capture(CapturePreviewRequest {
                text: request.text.clone(),
                now_iso: request.now_iso.clone(),
                timezone: request.timezone.clone(),
                locale: request.locale.clone(),
                known_assignees: request.known_assignees.clone(),
                settings,
            }),
            &request,
            observe_schedule_failure,
        ),
        Err(error) => runtime_preview_result_to_dto(
            CapturePreviewResult::unsupported(error.code(), error.message()),
            &request,
            observe_schedule_failure,
        ),
    }
}

fn runtime_preview_result_to_dto(
    result: CapturePreviewResult,
    request: &CapturePreviewRequestDto,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> CapturePreviewResultDto {
    let timezone = request.timezone.as_str();
    let unavailable_reason =
        collapse_capture_preview_unavailable_reason(result.unavailable_reason.as_deref());
    let candidates = result
        .candidates
        .into_iter()
        .filter_map(|candidate| {
            Some(CaptureIntentCandidateDto {
                kind: CaptureEditableKindDto::from_wire(candidate.kind)?,
                score: finite_capture_score(candidate.score),
            })
        })
        .collect();
    let warnings = result
        .warnings
        .into_iter()
        .map(|warning| collapse_capture_preview_warning(warning, unavailable_reason))
        .collect::<Vec<_>>();
    let confidence = finite_capture_score(result.confidence);
    let mut instants = PreviewScheduleInstants::from_schedule(
        result.schedule.as_ref(),
        timezone,
        observe_schedule_failure,
    );
    if let Some(picked_at) = request.picked_time_at.as_deref() {
        let reminder_day = result
            .schedule
            .as_ref()
            .and_then(|schedule| schedule.start.as_ref())
            .filter(|start| start.all_day)
            .map(|start| start.date.as_str());
        let kept = facets_capture_parser::keep_picked_time(
            &mut instants.task_due,
            &mut instants.event_schedule,
            &mut instants.reminder_trigger_at,
            reminder_day,
            picked_at,
            request.picked_end_time_at.as_deref(),
            timezone,
            observe_schedule_failure,
        );
        if let Err(diagnostic_discard_error) = kept {
            drop(diagnostic_discard_error);
        }
    }

    match result.kind {
        "task" => match result.task {
            Some(task) => CapturePreviewResultDto::Task {
                confidence,
                candidates,
                draft: editable_task_draft_from_preview(&task, &instants),
                task: capture_work_draft_to_dto(task, &instants),
                warnings,
            },
            None => invalid_capture_preview_result(confidence, candidates, warnings),
        },
        "calendar-event" => match result.event {
            Some(event) => CapturePreviewResultDto::CalendarEvent {
                confidence,
                candidates,
                draft: editable_calendar_draft_from_preview(&event, &instants),
                event: calendar_event_draft_to_dto(event, &instants),
                warnings,
            },
            None => invalid_capture_preview_result(confidence, candidates, warnings),
        },
        "reminder" => match result.reminder {
            Some(reminder) => CapturePreviewResultDto::Reminder {
                confidence,
                candidates,
                draft: editable_reminder_draft_from_preview(&reminder, &instants),
                reminder: capture_reminder_draft_to_dto(reminder, &instants),
                warnings,
            },
            None => invalid_capture_preview_result(confidence, candidates, warnings),
        },
        "thought" => match result.thought {
            Some(thought) => CapturePreviewResultDto::Thought {
                confidence,
                candidates,
                draft: CaptureEditablePreviewDraftDto::Thought {
                    text: thought.text.clone(),
                },
                thought: CaptureThoughtDraftDto { text: thought.text },
                warnings,
            },
            None => invalid_capture_preview_result(confidence, candidates, warnings),
        },
        "ambiguous" => CapturePreviewResultDto::Ambiguous {
            confidence,
            candidates,
            warnings,
        },
        "unsupported" => CapturePreviewResultDto::Unsupported {
            confidence,
            candidates,
            unavailable_reason: unavailable_reason
                .unwrap_or(CapturePreviewUnavailableReasonDto::CapturePreviewUnavailable),
            warnings,
        },
        _ => invalid_capture_preview_result(confidence, candidates, warnings),
    }
}

fn invalid_capture_preview_result(
    confidence: f64,
    candidates: Vec<CaptureIntentCandidateDto>,
    mut warnings: Vec<CapturePreviewWarningDto>,
) -> CapturePreviewResultDto {
    warnings.push(CapturePreviewWarningDto {
        code: CapturePreviewUnavailableReasonDto::CapturePreviewUnavailable
            .as_str()
            .to_string(),
        severity: CapturePreviewWarningSeverityDto::Warning,
        message: "Capture preview is unavailable.".to_string(),
    });
    CapturePreviewResultDto::Unsupported {
        confidence,
        candidates,
        unavailable_reason: CapturePreviewUnavailableReasonDto::CapturePreviewUnavailable,
        warnings,
    }
}

struct PreviewScheduleInstants {
    event_schedule: Option<CaptureEventSchedule>,
    alert_at: Option<String>,
    reminder_trigger_at: Option<String>,
    task_due: Option<CaptureTaskDue>,
    recurrence: Option<CaptureRecurrenceDto>,
}

impl PreviewScheduleInstants {
    fn from_schedule(
        schedule: Option<&PreviewSchedule>,
        timezone: &str,
        observe_schedule_failure: &dyn Fn(CaptureScheduleError),
    ) -> Self {
        let instant = |moment: Option<&PreviewMoment>| {
            moment.and_then(|value| preview_moment_utc_instant(value, observe_schedule_failure))
        };
        Self {
            event_schedule: preview_event_schedule(schedule, observe_schedule_failure),
            alert_at: instant(schedule.and_then(|s| s.alert_at.as_ref())),
            reminder_trigger_at: schedule.and_then(|s| {
                preview_reminder_trigger_utc_instant(s, timezone, observe_schedule_failure)
            }),
            task_due: preview_task_due(schedule, observe_schedule_failure),
            recurrence: schedule
                .and_then(|schedule| schedule.recurrence.as_ref())
                .map(|recurrence| CaptureRecurrenceDto {
                    rrule: Some(recurrence.rrule.clone()),
                    timezone: timezone.to_string(),
                    label: {
                        let unit = match recurrence.frequency.rrule() {
                            "MINUTELY" => "minute",
                            "HOURLY" => "hour",
                            "DAILY" => "day",
                            "WEEKLY" => "week",
                            "MONTHLY" => "month",
                            _ => "year",
                        };
                        let mut label = if recurrence.interval == 1 {
                            format!("Every {unit}")
                        } else {
                            format!("Every {} {unit}s", recurrence.interval)
                        };
                        if let Some(days) = &recurrence.days {
                            label.push_str(&format!(" on {}", days.join(", ")));
                        }
                        label
                    },
                    exdates: recurrence
                        .exdates
                        .iter()
                        .map(|date| {
                            date.split_once('T')
                                .map_or(date.as_str(), |(date, _)| date)
                                .to_owned()
                        })
                        .collect(),
                }),
        }
    }
}

fn capture_recurrence_with_label(
    recurrence: &Option<CaptureRecurrenceDto>,
    label: Option<&str>,
) -> Option<CaptureRecurrenceDto> {
    recurrence.clone().map(|mut recurrence| {
        if let Some(label) = label.filter(|label| !label.trim().is_empty()) {
            recurrence.label = label.to_string();
        }
        recurrence
    })
}

fn editable_task_draft_from_preview(
    task: &CapturePreviewTaskDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureEditablePreviewDraftDto {
    CaptureEditablePreviewDraftDto::Task {
        recurrence: capture_recurrence_with_label(
            &instants.recurrence,
            task.recurrence_text.as_deref(),
        ),
        title: task.title.clone(),
        due: instants.task_due.clone().map(CaptureTaskDueDto::from),
        due_date_text: task.due_date_text.clone(),
        due_time_text: task.due_time_text.clone(),
        priority: task
            .priority
            .as_deref()
            .and_then(CaptureTaskPriorityDto::from_wire),
    }
}

fn editable_calendar_draft_from_preview(
    event: &CapturePreviewCalendarEventDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureEditablePreviewDraftDto {
    CaptureEditablePreviewDraftDto::CalendarEvent {
        recurrence: capture_recurrence_with_label(
            &instants.recurrence,
            event.recurrence_text.as_deref(),
        ),
        title: event
            .title
            .clone()
            .unwrap_or_else(|| "Untitled event".to_string()),
        schedule: instants
            .event_schedule
            .clone()
            .map(CaptureEventScheduleDto::from),
        date_text: event.date_text.clone(),
        time_text: event.time_text.clone(),
        end_time_text: event.end_time_text.clone(),
        duration_minutes: event.duration_minutes,
        location: event.location.clone(),
    }
}

fn editable_reminder_draft_from_preview(
    reminder: &CapturePreviewReminderDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureEditablePreviewDraftDto {
    CaptureEditablePreviewDraftDto::Reminder {
        recurrence: instants.recurrence.clone(),
        title: reminder.title.clone(),
        remind_at: instants.reminder_trigger_at.clone(),
        remind_at_text: reminder.remind_at_text.clone(),
        location: reminder.location.clone(),
    }
}

fn collapse_capture_preview_unavailable_reason(
    reason: Option<&str>,
) -> Option<CapturePreviewUnavailableReasonDto> {
    reason.map(|reason| {
        CapturePreviewUnavailableReasonDto::from_str(reason)
            .unwrap_or(CapturePreviewUnavailableReasonDto::CapturePreviewUnavailable)
    })
}

fn collapse_capture_preview_warning(
    warning: CapturePreviewWarning,
    unavailable_reason: Option<CapturePreviewUnavailableReasonDto>,
) -> CapturePreviewWarningDto {
    let severity = CapturePreviewWarningSeverityDto::from_wire(&warning.severity);
    let (code, message) = match warning.code.as_str() {
        code if code == CapturePreviewUnavailableReasonDto::CaptureTextRequired.as_str() => (
            CapturePreviewUnavailableReasonDto::CaptureTextRequired.as_str(),
            "Capture preview requires non-empty text.",
        ),
        INTENT_AMBIGUOUS_WARNING_CODE => (
            INTENT_AMBIGUOUS_WARNING_CODE,
            "Intent is ambiguous between multiple categories.",
        ),
        _ => match unavailable_reason {
            Some(reason) => (
                reason.as_str(),
                match reason {
                    CapturePreviewUnavailableReasonDto::CaptureTextRequired => {
                        "Capture preview requires non-empty text."
                    }
                    CapturePreviewUnavailableReasonDto::CapturePreviewUnavailable => {
                        "Capture preview is unavailable."
                    }
                },
            ),
            None => (
                CAPTURE_PREVIEW_WARNING_CODE,
                "Capture preview emitted a coarse warning.",
            ),
        },
    };
    CapturePreviewWarningDto {
        code: code.to_string(),
        severity,
        message: message.to_string(),
    }
}

fn capture_work_draft_to_dto(
    preview: CapturePreviewTaskDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureTaskDraftDto {
    CaptureTaskDraftDto {
        title: preview.title,
        assignees: preview.assignees,
        assignee_choices: vec![],
        project_hint: preview.project_hint,
        tags: preview.tags,
        priority: preview
            .priority
            .as_deref()
            .and_then(CaptureTaskPriorityDto::from_wire),
        status: preview.status,
        due: instants.task_due.clone().map(CaptureTaskDueDto::from),
        due_date_text: preview.due_date_text,
        due_time_text: preview.due_time_text,
        duration_text: preview.duration_text,
        recurrence_text: preview.recurrence_text,
        recurrence_start_text: preview.recurrence_start_text,
        recurrence_end_text: preview.recurrence_end_text,
        recurrence_exceptions: preview
            .recurrence_exceptions
            .into_iter()
            .map(recurrence_exception_to_dto)
            .collect(),
    }
}

fn capture_reminder_draft_to_dto(
    preview: CapturePreviewReminderDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureReminderDraftDto {
    CaptureReminderDraftDto {
        title: preview.title,
        remind_at: instants.reminder_trigger_at.clone(),
        remind_at_text: preview.remind_at_text,
        recurrence: preview
            .recurrence
            .and_then(capture_reminder_recurrence_to_dto),
        recurrence_start_text: preview.recurrence_start_text,
        recurrence_end_text: preview.recurrence_end_text,
        recurrence_exceptions: preview
            .recurrence_exceptions
            .into_iter()
            .map(recurrence_exception_to_dto)
            .collect(),
        recurrence_window_text: preview.recurrence_window_text,
        location: preview.location,
        context_hint: preview.context_hint,
    }
}

fn capture_reminder_recurrence_to_dto(
    recurrence: facets_capture_parser::CapturePreviewReminderRecurrence,
) -> Option<CaptureReminderRecurrenceDto> {
    let frequency = CaptureReminderFrequencyDto::from_wire(&recurrence.frequency)?;
    let days = match recurrence.days {
        Some(days) => Some(
            days.into_iter()
                .map(|day| CaptureRecurrenceWeekdayDto::from_wire(&day))
                .collect::<Option<Vec<_>>>()?,
        ),
        None => None,
    };
    Some(CaptureReminderRecurrenceDto {
        frequency,
        interval: recurrence.interval,
        days,
    })
}

fn finite_capture_score(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn calendar_event_draft_to_dto(
    event: CapturePreviewCalendarEventDraft,
    instants: &PreviewScheduleInstants,
) -> CaptureCalendarEventDraftDto {
    CaptureCalendarEventDraftDto {
        title: event.title,
        schedule: instants
            .event_schedule
            .clone()
            .map(CaptureEventScheduleDto::from),
        alert_at: instants.alert_at.clone(),
        date_text: event.date_text,
        time_text: event.time_text,
        end_time_text: event.end_time_text,
        duration_minutes: event.duration_minutes,
        location: event.location,
        recurrence_text: event.recurrence_text,
        recurrence_start_text: event.recurrence_start_text,
        recurrence_end_text: event.recurrence_end_text,
        recurrence_exceptions: event
            .recurrence_exceptions
            .into_iter()
            .map(recurrence_exception_to_dto)
            .collect(),
        alert_offset_minutes: event.alert_offset_minutes,
        attendees: event.attendees,
    }
}

fn recurrence_exception_to_dto(
    value: CapturePreviewRecurrenceException,
) -> CaptureRecurrenceExceptionDto {
    CaptureRecurrenceExceptionDto {
        raw: value.raw,
        condition: value.condition,
        action: value.action,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facets_capture_parser::CapturePreviewReminderRecurrence;

    #[test]
    fn capture_recurrence_projection_rejects_unknown_frequency_or_weekday() {
        for recurrence in [
            CapturePreviewReminderRecurrence {
                frequency: "hourly".to_string(),
                interval: 1,
                days: None,
            },
            CapturePreviewReminderRecurrence {
                frequency: "weekly".to_string(),
                interval: 1,
                days: Some(vec!["funday".to_string()]),
            },
        ] {
            assert!(capture_reminder_recurrence_to_dto(recurrence).is_none());
        }

        let recurrence = capture_reminder_recurrence_to_dto(CapturePreviewReminderRecurrence {
            frequency: "weekly".to_string(),
            interval: 2,
            days: Some(vec!["monday".to_string(), "friday".to_string()]),
        })
        .expect("declared recurrence values should project");
        assert_eq!(recurrence.frequency, CaptureReminderFrequencyDto::Weekly);
        assert_eq!(
            recurrence.days,
            Some(vec![
                CaptureRecurrenceWeekdayDto::Monday,
                CaptureRecurrenceWeekdayDto::Friday,
            ])
        );
    }
}
