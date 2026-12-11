use super::operational_text::{
    is_local_date, is_timestamp, is_valid_record_id, js_cmp, js_non_blank, js_trim, same_instant,
    utf16_len,
};
use facets_runtime_foundation::uri_component::encode_uri_component;
use facets_store::{
    SearchMetadataRow, OPERATIONAL_EVENT_COLLECTION, OPERATIONAL_META_COLLECTION,
    OPERATIONAL_REMINDER_COLLECTION, OPERATIONAL_TASK_COLLECTION,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use yrs::updates::decoder::Decode;
use yrs::{
    any::Number, Any, ClientID, Doc, Map, MapPrelim, MapRef, OffsetKind, Options, Out, ReadTxn,
    Transact, TransactionMut, Update, WriteTxn,
};

const SCHEMA_VERSION: i64 = 1;
const MAX_TITLE: usize = 4_000;
const MAX_LOCATION: usize = 2_000;
const MAX_PRIORITY: usize = 64;
const MAX_TIMEZONE: usize = 128;
const MAX_TIMESTAMP: usize = 64;
const MAX_IDENTIFIER: usize = 1_024;
const MAX_SCHEDULE_GENERATION: usize = 2_048;
const MAX_RECURRENCE_JSON: usize = 4_096;
const MAX_LIB0_VAR_INT: i64 = 0x7FFF_FFFF;
const TASK_FIELDS: [&str; 13] = [
    "sourceProjectId",
    "title",
    "createdBy",
    "createdAt",
    "updatedAt",
    "archivedAt",
    "parentItemId",
    "status",
    "priority",
    "recurrence",
    "due",
    "category",
    "assignedUserIds",
];
const EVENT_FIELDS: [&str; 11] = [
    "sourceProjectId",
    "title",
    "createdBy",
    "createdAt",
    "updatedAt",
    "archivedAt",
    "parentItemId",
    "schedule",
    "location",
    "participantUserIds",
    "recurrence",
];
const REMINDER_FIELDS: [&str; 8] = [
    "itemId",
    "sourceProjectId",
    "title",
    "createdAt",
    "updatedAt",
    "location",
    "schedule",
    "lifecycle",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationalItemKind {
    Task,
    Event,
    Reminder,
}

impl OperationalItemKind {
    fn command_kind(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Reminder => "reminder",
        }
    }
}

fn assignee_field(collection: &str) -> &'static str {
    if collection == OPERATIONAL_EVENT_COLLECTION {
        "participantUserIds"
    } else {
        "assignedUserIds"
    }
}

pub fn operational_item_alerts_account(assignee_ids: &[String], account_subject: &str) -> bool {
    assignee_ids.is_empty() || assignee_ids.iter().any(|id| id == account_subject)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalMutationRefusal {
    InvalidMutation,
    FieldTooLong,
    EntityIdConflict,
    EntityOutOfScope,
    StateUnreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationalTaskDue {
    At { at: String },
    Date { date: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationalEventSchedule {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationalMutation {
    CreateTask {
        item_id: String,
        source_project_id: Option<String>,
        title: String,
        priority: Option<String>,
        due: Option<OperationalTaskDue>,
        recurrence_json: Option<String>,
        assignee_ids: Vec<String>,
    },
    CompleteTask {
        item_id: String,
        source_project_id: Option<String>,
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
        occurrence: Option<String>,
    },
    DeleteTask {
        item_id: String,
        source_project_id: Option<String>,
        occurrence: Option<String>,
    },
    CreateEvent {
        item_id: String,
        source_project_id: Option<String>,
        title: String,
        schedule: OperationalEventSchedule,
        recurrence_json: Option<String>,
        location: Option<String>,
        assignee_ids: Vec<String>,
    },
    DeleteEvent {
        item_id: String,
        source_project_id: Option<String>,
        occurrence: Option<String>,
    },
    CreateReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        title: String,
        remind_at: String,
        recurrence_json: Option<String>,
        location: Option<String>,
        schedule_generation: String,
        assignee_ids: Vec<String>,
    },
    DismissReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        occurrence: Option<String>,
    },
    SnoozeReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        until: String,
        occurrence: Option<String>,
    },
    DeleteReminder {
        reminder_id: String,
        source_project_id: Option<String>,
        occurrence: Option<String>,
    },
    Assign {
        kind: OperationalItemKind,
        item_id: String,
        source_project_id: Option<String>,
        assignee_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalTaskState {
    Todo,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalTaskStatus {
    pub status: OperationalTaskState,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationalTaskRecord {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub status: OperationalTaskStatus,
    pub priority: Option<String>,
    pub due: Option<OperationalTaskDue>,
    pub updated_at: String,
    pub recurrence: Value,
    pub assignee_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationalEventRecord {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub schedule: OperationalEventSchedule,
    pub location: Option<String>,
    pub updated_at: String,
    pub recurrence: Value,
    pub assignee_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationalReminderSchedule {
    pub remind_at: String,
    pub channels: Vec<String>,
    pub snoozed_until: Option<String>,
    pub recurrence: Value,
    pub schedule_generation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalReminderLifecycle {
    pub fired_at: Option<String>,
    pub dismissed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationalReminderRecord {
    pub id: String,
    pub source_project_id: Option<String>,
    pub title: String,
    pub schedule: OperationalReminderSchedule,
    pub lifecycle: OperationalReminderLifecycle,
    pub location: Option<String>,
    pub updated_at: String,
    pub assignee_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationalRecords {
    pub tasks: Vec<OperationalTaskRecord>,
    pub events: Vec<OperationalEventRecord>,
    pub reminders: Vec<OperationalReminderRecord>,
    pub schema_version: u64,
    pub invalid_record_ids: usize,
}

impl OperationalRecords {
    pub fn for_active_members(mut self, is_active: impl Fn(&str) -> bool) -> Self {
        let keep = |ids: &mut Vec<String>| ids.retain(|id| is_active(id));
        self.tasks
            .iter_mut()
            .for_each(|task| keep(&mut task.assignee_ids));
        self.events
            .iter_mut()
            .for_each(|event| keep(&mut event.assignee_ids));
        self.reminders
            .iter_mut()
            .for_each(|reminder| keep(&mut reminder.assignee_ids));
        self
    }
}

pub fn apply_operational_mutation(
    state: Option<&[u8]>,
    writer_client_id: u64,
    authored_at: &str,
    mutation: &OperationalMutation,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) -> Result<Option<Vec<u8>>, OperationalMutationRefusal> {
    let doc = operational_doc(state, writer_client_id)?;
    let command = operational_command(authored_at, mutation);
    apply_local_mutation(&doc, &command, next_task_due)
}

pub fn operational_entity_id_for_client_mutation(
    kind: &str,
    space_id: &str,
    source_project_id: Option<&str>,
    client_mutation_id: &str,
) -> String {
    format!(
        "{kind}:{space_id}:{}:mutation:{}",
        source_project_id.unwrap_or("space"),
        encode_uri_component(client_mutation_id)
    )
}

pub fn operational_mutation_alerts_members(
    state: Option<&[u8]>,
    mutation: &OperationalMutation,
) -> Option<Vec<String>> {
    let records = || project_operational_records(state);
    let new_item =
        |exists: bool, assignee_ids: &Vec<String>| (!exists).then(|| assignee_ids.clone());
    match mutation {
        OperationalMutation::CreateTask {
            item_id,
            due,
            assignee_ids,
            ..
        } => new_item(
            records()
                .tasks
                .iter()
                .any(|task| task.id == *item_id && task.due == *due),
            assignee_ids,
        ),
        OperationalMutation::CreateEvent {
            item_id,
            schedule,
            assignee_ids,
            ..
        } => new_item(
            records()
                .events
                .iter()
                .any(|event| event.id == *item_id && event.schedule == *schedule),
            assignee_ids,
        ),
        OperationalMutation::CreateReminder {
            reminder_id,
            remind_at,
            assignee_ids,
            ..
        } => new_item(
            records().reminders.iter().any(|reminder| {
                reminder.id == *reminder_id && reminder.schedule.remind_at == *remind_at
            }),
            assignee_ids,
        ),
        OperationalMutation::Assign {
            kind,
            item_id,
            assignee_ids,
            ..
        } => {
            let records = records();
            let before = match kind {
                OperationalItemKind::Task => records
                    .tasks
                    .iter()
                    .find(|task| task.id == *item_id)
                    .map(|task| &task.assignee_ids),
                OperationalItemKind::Event => records
                    .events
                    .iter()
                    .find(|event| event.id == *item_id)
                    .map(|event| &event.assignee_ids),
                OperationalItemKind::Reminder => records
                    .reminders
                    .iter()
                    .find(|reminder| reminder.id == *item_id)
                    .map(|reminder| &reminder.assignee_ids),
            }?;
            let added: Vec<String> = assignee_ids
                .iter()
                .filter(|id| !before.contains(id))
                .cloned()
                .collect();
            (!added.is_empty()).then_some(added)
        }
        OperationalMutation::CompleteTask { .. }
        | OperationalMutation::ReopenTask { .. }
        | OperationalMutation::RescheduleTask { .. }
        | OperationalMutation::DeleteTask { .. }
        | OperationalMutation::DeleteEvent { .. }
        | OperationalMutation::DismissReminder { .. }
        | OperationalMutation::SnoozeReminder { .. }
        | OperationalMutation::DeleteReminder { .. } => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalActivityVerb {
    Added,
    AssignedYou,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalActivity {
    pub verb: OperationalActivityVerb,
    pub kind: OperationalItemKind,
    pub item_id: String,
    pub source_project_id: Option<String>,
    pub title: String,
}

pub fn operational_activity_alerting(
    before: &OperationalRecords,
    after: &OperationalRecords,
    account_subject: &str,
) -> Vec<OperationalActivity> {
    let assigned = |ids: &[String]| ids.iter().any(|id| id == account_subject);
    let before = activity_items(before)
        .map(|(kind, id, _, _, assignees)| ((kind, id), assignees))
        .collect::<std::collections::HashMap<_, _>>();
    activity_items(after)
        .filter_map(|(kind, id, project, title, assignees)| {
            let verb = match before.get(&(kind, id)) {
                None if operational_item_alerts_account(assignees, account_subject) => {
                    OperationalActivityVerb::Added
                }
                Some(was) if !assigned(was) && assigned(assignees) => {
                    OperationalActivityVerb::AssignedYou
                }
                _ => return None,
            };
            Some(OperationalActivity {
                verb,
                kind,
                item_id: id.clone(),
                source_project_id: project.clone(),
                title: title.clone(),
            })
        })
        .collect()
}

type ActivityItem<'a> = (
    OperationalItemKind,
    &'a String,
    &'a Option<String>,
    &'a String,
    &'a Vec<String>,
);

fn activity_items(records: &OperationalRecords) -> impl Iterator<Item = ActivityItem<'_>> {
    use OperationalItemKind::{Event, Reminder, Task};
    let tasks = records.tasks.iter().map(|item| {
        (
            Task,
            &item.id,
            &item.source_project_id,
            &item.title,
            &item.assignee_ids,
        )
    });
    let events = records.events.iter().map(|item| {
        (
            Event,
            &item.id,
            &item.source_project_id,
            &item.title,
            &item.assignee_ids,
        )
    });
    let reminders = records.reminders.iter().map(|item| {
        (
            Reminder,
            &item.id,
            &item.source_project_id,
            &item.title,
            &item.assignee_ids,
        )
    });
    tasks.chain(events).chain(reminders)
}

pub fn project_operational_records(state: Option<&[u8]>) -> OperationalRecords {
    project(&operational_doc(state, 1).unwrap_or_else(|_unreadable| Doc::new()))
}

pub fn operational_search_rows(
    space_id: &facets_sync::SpaceId,
    records: &OperationalRecords,
) -> Vec<SearchMetadataRow> {
    let row = |entity_kind: &str,
               entity_id: &str,
               source_project_id: &Option<String>,
               title: &str,
               body: String,
               updated_at: &str| SearchMetadataRow {
        search_id: format!("{space_id}:{entity_kind}:{entity_id}"),
        entity_kind: entity_kind.to_string(),
        entity_id: entity_id.to_string(),
        space_id: Some(space_id.clone()),
        source_project_id: source_project_id.clone(),
        title: title.to_string(),
        body,
        updated_at: Some(updated_at.to_string()),
    };
    let tasks = records.tasks.iter().map(|task| {
        let due = task.due.as_ref().map(OperationalTaskDue::text);
        let status = match task.status.status {
            OperationalTaskState::Todo => "todo",
            OperationalTaskState::Done => "done",
        };
        row(
            "task",
            &task.id,
            &task.source_project_id,
            &task.title,
            search_body(&[
                Some(status),
                task.priority.as_deref(),
                due,
                task.status.completed_at.as_deref(),
            ]),
            &task.updated_at,
        )
    });
    let events = records.events.iter().map(|event| {
        let body = match &event.schedule {
            OperationalEventSchedule::At {
                start_at,
                end_at,
                timezone,
            } => search_body(&[
                Some(start_at),
                end_at.as_deref(),
                timezone.as_deref(),
                event.location.as_deref(),
            ]),
            OperationalEventSchedule::Date {
                start_date,
                end_date,
            } => search_body(&[Some(start_date), Some(end_date), event.location.as_deref()]),
        };
        row(
            "event",
            &event.id,
            &event.source_project_id,
            &event.title,
            body,
            &event.updated_at,
        )
    });
    let reminders = records.reminders.iter().map(|reminder| {
        row(
            "reminder",
            &reminder.id,
            &reminder.source_project_id,
            &reminder.title,
            search_body(&[
                Some(&reminder.schedule.remind_at),
                reminder.schedule.snoozed_until.as_deref(),
                reminder.lifecycle.fired_at.as_deref(),
                reminder.lifecycle.dismissed_at.as_deref(),
                reminder.location.as_deref(),
            ]),
            &reminder.updated_at,
        )
    });
    tasks.chain(events).chain(reminders).collect()
}

fn search_body(parts: &[Option<&str>]) -> String {
    parts
        .iter()
        .flatten()
        .map(|part| js_trim(part))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn operational_doc(
    state: Option<&[u8]>,
    client_id: u64,
) -> Result<Doc, OperationalMutationRefusal> {
    let mut options = Options::with_client_id(ClientID::new(client_id));
    options.offset_kind = OffsetKind::Utf16;
    let doc = Doc::with_options(options);
    let Some(state) = state else {
        return Ok(doc);
    };
    let Ok(update) = Update::decode_v1(state) else {
        return Err(OperationalMutationRefusal::StateUnreadable);
    };
    if doc.transact_mut().apply_update(update).is_err() {
        return Err(OperationalMutationRefusal::StateUnreadable);
    }
    Ok(doc)
}

fn text(value: &str) -> Any {
    Any::String(value.into())
}

fn nullable_text(value: Option<&String>) -> Any {
    value.map_or(Any::Null, |value| text(value))
}

impl OperationalTaskDue {
    fn text(&self) -> &str {
        match self {
            Self::At { at } => at,
            Self::Date { date } => date,
        }
    }

    fn as_any(&self) -> Any {
        match self {
            Self::At { at } => object(&[("kind", text("at")), ("at", text(at))]),
            Self::Date { date } => object(&[("kind", text("date")), ("date", text(date))]),
        }
    }

    fn from_any(value: &Any) -> Option<Self> {
        let Any::Map(fields) = value else { return None };
        match (fields.get("kind"), fields.get("at"), fields.get("date")) {
            (Some(Any::String(kind)), Some(Any::String(at)), _) if &**kind == "at" => {
                Some(Self::At { at: at.to_string() })
            }
            (Some(Any::String(kind)), _, Some(Any::String(date))) if &**kind == "date" => {
                Some(Self::Date {
                    date: date.to_string(),
                })
            }
            _ => None,
        }
    }
}

impl OperationalEventSchedule {
    fn as_any(&self) -> Any {
        match self {
            Self::At {
                start_at,
                end_at,
                timezone,
            } => object(&[
                ("kind", text("at")),
                ("startAt", text(start_at)),
                ("endAt", nullable_text(end_at.as_ref())),
                ("timezone", nullable_text(timezone.as_ref())),
            ]),
            Self::Date {
                start_date,
                end_date,
            } => object(&[
                ("kind", text("date")),
                ("startDate", text(start_date)),
                ("endDate", text(end_date)),
            ]),
        }
    }

    fn from_any(value: &Any) -> Option<Self> {
        let Any::Map(fields) = value else { return None };
        let string = |key: &str| match fields.get(key) {
            Some(Any::String(value)) => Some(value.to_string()),
            _ => None,
        };
        match fields.get("kind") {
            Some(Any::String(kind)) if &**kind == "at" => Some(Self::At {
                start_at: string("startAt")?,
                end_at: string("endAt"),
                timezone: string("timezone"),
            }),
            Some(Any::String(kind)) if &**kind == "date" => Some(Self::Date {
                start_date: string("startDate")?,
                end_date: string("endDate")?,
            }),
            _ => None,
        }
    }
}

fn operational_command(authored_at: &str, mutation: &OperationalMutation) -> Any {
    let project = |source_project_id: &Option<String>| nullable_text(source_project_id.as_ref());
    let recurrence = |recurrence_json: &Option<String>| nullable_text(recurrence_json.as_ref());
    let item = |kind: &str, item_id: &str, source_project_id: &Option<String>| {
        object(&[
            ("kind", text(kind)),
            ("itemId", text(item_id)),
            ("sourceProjectId", project(source_project_id)),
        ])
    };
    let reminder = |kind: &str, reminder_id: &str, source_project_id: &Option<String>| {
        object(&[
            ("kind", text(kind)),
            ("reminderId", text(reminder_id)),
            ("sourceProjectId", project(source_project_id)),
        ])
    };
    let mutation = match mutation {
        OperationalMutation::CreateTask {
            item_id,
            source_project_id,
            title,
            priority,
            due,
            recurrence_json,
            assignee_ids,
        } => object(&[
            ("kind", text("createTask")),
            ("assignees", ids(assignee_ids)),
            ("itemId", text(item_id)),
            ("sourceProjectId", project(source_project_id)),
            ("title", text(title)),
            ("priority", nullable_text(priority.as_ref())),
            (
                "due",
                due.as_ref().map_or(Any::Null, OperationalTaskDue::as_any),
            ),
            ("recurrenceJson", recurrence(recurrence_json)),
        ]),
        OperationalMutation::CompleteTask {
            item_id,
            source_project_id,
            occurrence,
        } => occurrence_of(item("completeTask", item_id, source_project_id), occurrence),
        OperationalMutation::ReopenTask {
            item_id,
            source_project_id,
        } => item("reopenTask", item_id, source_project_id),
        OperationalMutation::RescheduleTask {
            item_id,
            source_project_id,
            at,
            occurrence,
        } => object(&[
            ("kind", text("rescheduleTask")),
            ("itemId", text(item_id)),
            ("sourceProjectId", project(source_project_id)),
            ("at", text(at)),
            ("occurrence", nullable_text(occurrence.as_ref())),
        ]),
        OperationalMutation::DeleteTask {
            item_id,
            source_project_id,
            occurrence,
        } => occurrence_of(item("deleteTask", item_id, source_project_id), occurrence),
        OperationalMutation::CreateEvent {
            item_id,
            source_project_id,
            title,
            schedule,
            recurrence_json,
            location,
            assignee_ids,
        } => object(&[
            ("kind", text("createEvent")),
            ("assignees", ids(assignee_ids)),
            ("itemId", text(item_id)),
            ("sourceProjectId", project(source_project_id)),
            ("title", text(title)),
            ("schedule", schedule.as_any()),
            ("recurrenceJson", recurrence(recurrence_json)),
            ("location", nullable_text(location.as_ref())),
        ]),
        OperationalMutation::DeleteEvent {
            item_id,
            source_project_id,
            occurrence,
        } => occurrence_of(item("deleteEvent", item_id, source_project_id), occurrence),
        OperationalMutation::CreateReminder {
            reminder_id,
            source_project_id,
            title,
            remind_at,
            recurrence_json,
            location,
            schedule_generation,
            assignee_ids,
        } => object(&[
            ("kind", text("createReminder")),
            ("assignees", ids(assignee_ids)),
            ("reminderId", text(reminder_id)),
            ("sourceProjectId", project(source_project_id)),
            ("title", text(title)),
            ("remindAt", text(remind_at)),
            ("recurrenceJson", recurrence(recurrence_json)),
            ("location", nullable_text(location.as_ref())),
            ("scheduleGeneration", text(schedule_generation)),
        ]),
        OperationalMutation::DismissReminder {
            reminder_id,
            source_project_id,
            occurrence,
        } => occurrence_of(
            reminder("dismissReminder", reminder_id, source_project_id),
            occurrence,
        ),
        OperationalMutation::SnoozeReminder {
            reminder_id,
            source_project_id,
            until,
            occurrence,
        } => object(&[
            ("kind", text("snoozeReminder")),
            ("reminderId", text(reminder_id)),
            ("sourceProjectId", project(source_project_id)),
            ("until", text(until)),
            ("occurrence", nullable_text(occurrence.as_ref())),
        ]),
        OperationalMutation::DeleteReminder {
            reminder_id,
            source_project_id,
            occurrence,
        } => occurrence_of(
            reminder("deleteReminder", reminder_id, source_project_id),
            occurrence,
        ),
        OperationalMutation::Assign {
            kind,
            item_id,
            source_project_id,
            assignee_ids,
        } => object(&[
            ("kind", text("assign")),
            ("itemKind", text(kind.command_kind())),
            ("itemId", text(item_id)),
            ("sourceProjectId", project(source_project_id)),
            ("assignees", ids(assignee_ids)),
        ]),
    };
    object(&[("authoredAt", text(authored_at)), ("mutation", mutation)])
}

fn ids(values: &[String]) -> Any {
    Any::Array(values.iter().map(|value| text(value)).collect())
}

fn occurrence_of(mutation: Any, occurrence: &Option<String>) -> Any {
    let Any::Map(fields) = mutation else {
        return mutation;
    };
    let mut fields = (*fields).clone();
    fields.insert("occurrence".into(), nullable_text(occurrence.as_ref()));
    Any::Map(Arc::new(fields))
}

fn apply_local_mutation(
    doc: &Doc,
    command: &Any,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) -> Result<Option<Vec<u8>>, OperationalMutationRefusal> {
    let authored_at = timestamp(field(command, "authoredAt"))?.to_string();
    let mutation = field(command, "mutation").ok_or(OperationalMutationRefusal::InvalidMutation)?;
    let op = validate(mutation)?;
    let before = doc.transact().state_vector();
    {
        let mut txn = doc.transact_mut();
        let target = check(&mut txn, &op)?;
        stamp_schema_version(&mut txn);
        write(&mut txn, &authored_at, op, target, next_task_due);
    }
    let txn = doc.transact();
    Ok((txn.state_vector() != before).then(|| txn.encode_diff_v1(&before)))
}

enum OperationalOp {
    CreateTask {
        id: String,
        project: Any,
        title: String,
        priority: Any,
        due: Any,
        recurrence: Any,
        assignees: Any,
    },
    SetTaskStatus {
        id: String,
        project: Any,
        done: bool,
        occurrence: Option<String>,
    },
    RescheduleTask {
        id: String,
        project: Any,
        at: String,
        occurrence: Option<String>,
    },
    Delete {
        collection: &'static str,
        id: String,
        project: Any,
        occurrence: Option<String>,
    },
    CreateEvent {
        id: String,
        project: Any,
        title: String,
        schedule: Any,
        recurrence: Any,
        location: Any,
        assignees: Any,
    },
    CreateReminder {
        id: String,
        project: Any,
        title: String,
        remind_at: String,
        location: Any,
        generation: String,
        recurrence: Any,
        assignees: Any,
    },
    DismissReminder {
        id: String,
        project: Any,
        occurrence: Option<String>,
    },
    SnoozeReminder {
        id: String,
        project: Any,
        until: String,
        occurrence: Option<String>,
    },
    Assign {
        collection: &'static str,
        id: String,
        project: Any,
        assignees: Any,
    },
}

fn validate(mutation: &Any) -> Result<OperationalOp, OperationalMutationRefusal> {
    use OperationalMutationRefusal::{FieldTooLong, InvalidMutation};
    let f = |key| field(mutation, key);
    let kind = match f("kind") {
        Some(Any::String(kind)) => kind.to_string(),
        _ => return Err(InvalidMutation),
    };
    Ok(match kind.as_str() {
        "createTask" => OperationalOp::CreateTask {
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            title: title(f("title"))?,
            priority: nullable_string(f("priority"), MAX_PRIORITY, InvalidMutation)?,
            due: task_due(f("due"))?,
            recurrence: recurrence(f("recurrenceJson").unwrap_or(&Any::Null))?,
            assignees: assignees(f("assignees"))?,
        },
        "completeTask" | "reopenTask" => OperationalOp::SetTaskStatus {
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            done: kind == "completeTask",
            occurrence: occurrence(f("occurrence"))?,
        },
        "rescheduleTask" => OperationalOp::RescheduleTask {
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            at: timestamp(f("at"))?.to_string(),
            occurrence: occurrence(f("occurrence"))?,
        },
        "deleteTask" | "deleteEvent" => OperationalOp::Delete {
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            occurrence: occurrence(f("occurrence"))?,
            collection: if kind == "deleteTask" {
                OPERATIONAL_TASK_COLLECTION
            } else {
                OPERATIONAL_EVENT_COLLECTION
            },
        },
        "createEvent" => OperationalOp::CreateEvent {
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            title: title(f("title"))?,
            schedule: event_schedule(f("schedule"))?,
            recurrence: recurrence(f("recurrenceJson").unwrap_or(&Any::Null))?,
            location: nullable_string(f("location"), MAX_LOCATION, FieldTooLong)?,
            assignees: assignees(f("assignees"))?,
        },
        "createReminder" => OperationalOp::CreateReminder {
            id: identifier(f("reminderId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            title: title(f("title"))?,
            remind_at: timestamp(f("remindAt"))?.to_string(),
            location: nullable_string(f("location"), MAX_LOCATION, FieldTooLong)?,
            generation: identifier(f("scheduleGeneration"), MAX_SCHEDULE_GENERATION)?,
            recurrence: recurrence(f("recurrenceJson").ok_or(InvalidMutation)?)?,
            assignees: assignees(f("assignees"))?,
        },
        "assign" => OperationalOp::Assign {
            collection: match f("itemKind") {
                Some(Any::String(kind)) if &**kind == "task" => OPERATIONAL_TASK_COLLECTION,
                Some(Any::String(kind)) if &**kind == "event" => OPERATIONAL_EVENT_COLLECTION,
                Some(Any::String(kind)) if &**kind == "reminder" => OPERATIONAL_REMINDER_COLLECTION,
                _ => return Err(InvalidMutation),
            },
            id: identifier(f("itemId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            assignees: assignees(f("assignees"))?,
        },
        "snoozeReminder" => OperationalOp::SnoozeReminder {
            id: identifier(f("reminderId"), MAX_IDENTIFIER)?,
            project: project_id(f("sourceProjectId"))?,
            until: timestamp(f("until"))?.to_string(),
            occurrence: occurrence(f("occurrence"))?,
        },
        "dismissReminder" | "deleteReminder" => {
            let id = identifier(f("reminderId"), MAX_IDENTIFIER)?;
            let project = project_id(f("sourceProjectId"))?;
            let occurrence = occurrence(f("occurrence"))?;
            if kind == "dismissReminder" {
                OperationalOp::DismissReminder {
                    id,
                    project,
                    occurrence,
                }
            } else {
                OperationalOp::Delete {
                    collection: OPERATIONAL_REMINDER_COLLECTION,
                    id,
                    project,
                    occurrence,
                }
            }
        }
        _ => return Err(InvalidMutation),
    })
}

enum OperationalTarget {
    New,
    Record(MapRef),
    Noop,
}

fn check(
    txn: &mut TransactionMut,
    op: &OperationalOp,
) -> Result<OperationalTarget, OperationalMutationRefusal> {
    let (collection, id, project, seen) = match op {
        OperationalOp::CreateTask { id, .. } => {
            return available(txn, OPERATIONAL_TASK_COLLECTION, id)
        }
        OperationalOp::CreateEvent { id, .. } => {
            return available(txn, OPERATIONAL_EVENT_COLLECTION, id)
        }
        OperationalOp::CreateReminder { id, .. } => {
            return available(txn, OPERATIONAL_REMINDER_COLLECTION, id)
        }
        OperationalOp::SetTaskStatus {
            id,
            project,
            occurrence,
            ..
        }
        | OperationalOp::RescheduleTask {
            id,
            project,
            occurrence,
            ..
        } => (OPERATIONAL_TASK_COLLECTION, id, project, occurrence),
        OperationalOp::DismissReminder {
            id,
            project,
            occurrence,
        }
        | OperationalOp::SnoozeReminder {
            id,
            project,
            occurrence,
            ..
        } => (OPERATIONAL_REMINDER_COLLECTION, id, project, occurrence),
        OperationalOp::Assign {
            collection,
            id,
            project,
            assignees,
        } => {
            let record = in_project(txn, collection, id, project)?;
            if record.contains_key(txn, "tombstone") {
                return Err(OperationalMutationRefusal::EntityOutOfScope);
            }
            let current = read_any(txn, &record, assignee_field(collection));
            return Ok(if current.as_ref() == Some(assignees) {
                OperationalTarget::Noop
            } else {
                OperationalTarget::Record(record)
            });
        }
        OperationalOp::Delete {
            collection,
            id,
            project,
            occurrence,
        } => {
            let record = in_project(txn, collection, id, project)?;
            let seen = occurrence
                .as_deref()
                .filter(|_| *collection != OPERATIONAL_EVENT_COLLECTION);
            return Ok(
                if record.contains_key(txn, "tombstone") || !is_current(txn, &record, seen) {
                    OperationalTarget::Noop
                } else {
                    OperationalTarget::Record(record)
                },
            );
        }
    };
    let record = in_project(txn, collection, id, project)?;
    if record.contains_key(txn, "tombstone") {
        return Err(OperationalMutationRefusal::EntityOutOfScope);
    }
    if let OperationalOp::DismissReminder { .. } | OperationalOp::SnoozeReminder { .. } = op {
        let Some(Out::YMap(lifecycle)) = record.get(txn, "lifecycle") else {
            return Err(OperationalMutationRefusal::EntityOutOfScope);
        };
        if !matches!(lifecycle.get(txn, "dismissedAt"), Some(Out::Any(Any::Null))) {
            return Ok(OperationalTarget::Noop);
        }
    }
    Ok(if is_current(txn, &record, seen.as_deref()) {
        OperationalTarget::Record(record)
    } else {
        OperationalTarget::Noop
    })
}

fn available(
    txn: &mut TransactionMut,
    collection: &str,
    id: &str,
) -> Result<OperationalTarget, OperationalMutationRefusal> {
    if txn.get_or_insert_map(collection).contains_key(txn, id) {
        Err(OperationalMutationRefusal::EntityIdConflict)
    } else {
        Ok(OperationalTarget::New)
    }
}

fn in_project(
    txn: &mut TransactionMut,
    collection: &str,
    id: &str,
    project: &Any,
) -> Result<MapRef, OperationalMutationRefusal> {
    match txn.get_or_insert_map(collection).get(txn, id) {
        Some(Out::YMap(record)) if matches!(record.get(txn, "sourceProjectId"), Some(Out::Any(ref stored)) if stored == project) => {
            Ok(record)
        }
        _ => Err(OperationalMutationRefusal::EntityOutOfScope),
    }
}

fn js_number(value: &Any) -> Option<f64> {
    match value {
        Any::Number(Number::Int(number)) if number.abs() <= MAX_LIB0_VAR_INT => {
            Some(*number as f64)
        }
        Any::Number(Number::Float(number)) => Some(*number),
        _ => None,
    }
}

fn stamp_schema_version(txn: &mut TransactionMut) {
    let meta = txn.get_or_insert_map(OPERATIONAL_META_COLLECTION);
    let current = match meta.get(txn, "schemaVersion") {
        Some(Out::Any(value)) => js_number(&value),
        _ => None,
    };
    if current.is_none_or(|number| number < SCHEMA_VERSION as f64) {
        meta.insert(
            txn,
            "schemaVersion",
            Any::Number(Number::Int(SCHEMA_VERSION)),
        );
    }
}

fn write(
    txn: &mut TransactionMut,
    at: &str,
    op: OperationalOp,
    target: OperationalTarget,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) {
    let record = |txn: &mut TransactionMut, collection: &str, id: String| {
        txn.get_or_insert_map(collection)
            .insert(txn, id, MapPrelim::default())
    };
    match (op, target) {
        (_, OperationalTarget::Noop) => {}
        (
            OperationalOp::CreateTask {
                id,
                project,
                title,
                priority,
                due,
                recurrence,
                assignees,
            },
            _,
        ) => {
            let created = record(txn, OPERATIONAL_TASK_COLLECTION, id);
            set(
                txn,
                &created,
                &[
                    ("sourceProjectId", project),
                    ("title", text(&title)),
                    ("createdBy", Any::Null),
                    ("createdAt", text(at)),
                    ("updatedAt", text(at)),
                    ("archivedAt", Any::Null),
                    ("parentItemId", Any::Null),
                    (
                        "status",
                        object(&[("status", text("todo")), ("completedAt", Any::Null)]),
                    ),
                    ("priority", priority),
                    ("recurrence", recurrence),
                    ("due", due),
                    ("category", Any::Null),
                    ("assignedUserIds", assignees),
                ],
            );
        }
        (
            OperationalOp::CreateEvent {
                id,
                project,
                title,
                schedule,
                recurrence,
                location,
                assignees,
            },
            _,
        ) => {
            let created = record(txn, OPERATIONAL_EVENT_COLLECTION, id);
            set(
                txn,
                &created,
                &[
                    ("sourceProjectId", project),
                    ("title", text(&title)),
                    ("createdBy", Any::Null),
                    ("createdAt", text(at)),
                    ("updatedAt", text(at)),
                    ("archivedAt", Any::Null),
                    ("parentItemId", Any::Null),
                    ("schedule", schedule),
                    ("recurrence", recurrence),
                    ("location", location),
                    ("participantUserIds", assignees),
                ],
            );
            created.insert(txn, "skipped", MapPrelim::default());
        }
        (
            OperationalOp::CreateReminder {
                id,
                project,
                title,
                remind_at,
                location,
                generation,
                recurrence,
                assignees,
            },
            _,
        ) => {
            let created = record(txn, OPERATIONAL_REMINDER_COLLECTION, id);
            let schedule = object(&[
                ("remindAt", text(&remind_at)),
                ("channels", Any::Array(Arc::from([text("local")]))),
                ("snoozedUntil", Any::Null),
                ("recurrence", recurrence),
                ("scheduleGeneration", text(&generation)),
            ]);
            set(
                txn,
                &created,
                &[
                    ("itemId", Any::Null),
                    ("sourceProjectId", project),
                    ("title", text(&title)),
                    ("createdAt", text(at)),
                    ("updatedAt", text(at)),
                    ("location", location),
                    ("schedule", schedule),
                    ("assignedUserIds", assignees),
                ],
            );
            let lifecycle = created.insert(txn, "lifecycle", MapPrelim::default());
            set(
                txn,
                &lifecycle,
                &[("firedAt", Any::Null), ("dismissedAt", Any::Null)],
            );
        }
        (
            OperationalOp::Assign {
                collection,
                assignees,
                ..
            },
            OperationalTarget::Record(existing),
        ) => {
            set(
                txn,
                &existing,
                &[
                    (assignee_field(collection), assignees),
                    ("updatedAt", text(at)),
                ],
            );
        }
        (OperationalOp::SetTaskStatus { done, .. }, OperationalTarget::Record(existing)) => {
            if done && advance(txn, &existing, at, next_task_due) {
                return;
            }
            let status = if done {
                object(&[("status", text("done")), ("completedAt", text(at))])
            } else {
                object(&[("status", text("todo")), ("completedAt", Any::Null)])
            };
            set(
                txn,
                &existing,
                &[("status", status), ("updatedAt", text(at))],
            );
        }
        (OperationalOp::RescheduleTask { at: to, .. }, OperationalTarget::Record(existing)) => {
            let moved = if matches!(read_any(txn, &existing, "recurrence"), Some(Any::Map(_))) {
                ("snoozedUntil", text(&to))
            } else {
                ("due", OperationalTaskDue::At { at: to }.as_any())
            };
            set(txn, &existing, &[moved, ("updatedAt", text(at))]);
        }
        (OperationalOp::DismissReminder { id, .. }, OperationalTarget::Record(existing)) => {
            if advance_reminder(txn, &existing, &id, at, next_task_due) {
                return;
            }
            if let Some(Out::YMap(lifecycle)) = existing.get(txn, "lifecycle") {
                lifecycle.insert(txn, "dismissedAt", at);
                existing.insert(txn, "updatedAt", at);
            }
        }
        (OperationalOp::SnoozeReminder { id, until, .. }, OperationalTarget::Record(existing)) => {
            reschedule(
                txn,
                &existing,
                at,
                &[
                    ("snoozedUntil", text(&until)),
                    ("scheduleGeneration", text(&format!("snooze:{id}:{until}"))),
                ],
            );
        }
        (
            OperationalOp::Delete {
                collection: OPERATIONAL_EVENT_COLLECTION,
                occurrence: Some(occurrence),
                ..
            },
            OperationalTarget::Record(existing),
        ) if matches!(read_any(txn, &existing, "recurrence"), Some(Any::Map(_))) => {
            let skipped = match existing.get(txn, "skipped") {
                Some(Out::YMap(skipped)) => skipped,
                _ => existing.insert(txn, "skipped", MapPrelim::default()),
            };
            skipped.insert(txn, occurrence, at);
            existing.insert(txn, "updatedAt", at);
        }
        (
            OperationalOp::Delete {
                collection,
                id,
                occurrence,
                ..
            },
            OperationalTarget::Record(existing),
        ) => {
            let moved_on = occurrence.is_some()
                && if collection == OPERATIONAL_REMINDER_COLLECTION {
                    advance_reminder(txn, &existing, &id, at, next_task_due)
                } else {
                    advance(txn, &existing, at, next_task_due)
                };
            if !moved_on {
                existing.insert(txn, "tombstone", object(&[("deletedAt", text(at))]));
            }
        }
        (
            OperationalOp::SetTaskStatus { .. }
            | OperationalOp::RescheduleTask { .. }
            | OperationalOp::DismissReminder { .. }
            | OperationalOp::SnoozeReminder { .. }
            | OperationalOp::Delete { .. }
            | OperationalOp::Assign { .. },
            OperationalTarget::New,
        ) => {}
    }
}

fn advance(
    txn: &mut TransactionMut,
    record: &MapRef,
    at: &str,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) -> bool {
    let Some(due) = read_nullable_due(read_any(txn, record, "due")).flatten() else {
        return false;
    };
    let Some((next, recurrence)) = read_any(txn, record, "recurrence")
        .and_then(|recurrence| next_repeat(due.text(), &recurrence, due.text(), next_task_due))
    else {
        return false;
    };
    let due = match due {
        OperationalTaskDue::At { .. } => OperationalTaskDue::At { at: next },
        OperationalTaskDue::Date { .. } => OperationalTaskDue::Date { date: next },
    };
    set(
        txn,
        record,
        &[
            ("due", due.as_any()),
            ("recurrence", recurrence),
            ("snoozedUntil", Any::Null),
            ("updatedAt", text(at)),
        ],
    );
    true
}

fn is_current<R: ReadTxn>(txn: &R, record: &MapRef, seen: Option<&str>) -> bool {
    let Some(seen) = seen else {
        return true;
    };
    let current = match reminder_schedule(read_any(txn, record, "schedule")) {
        Some(schedule) => Some(schedule.snoozed_until.unwrap_or(schedule.remind_at)),
        None => moved_to(txn, record).or_else(|| {
            read_nullable_due(read_any(txn, record, "due"))
                .flatten()
                .map(|due| due.text().to_owned())
        }),
    };
    current.is_some_and(|current| same_instant(&current, seen))
}

fn advance_reminder(
    txn: &mut TransactionMut,
    record: &MapRef,
    id: &str,
    at: &str,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) -> bool {
    let Some(Any::Map(schedule)) = read_any(txn, record, "schedule") else {
        return false;
    };
    let (Some(Any::String(remind_at)), Some(recurrence)) =
        (schedule.get("remindAt"), schedule.get("recurrence"))
    else {
        return false;
    };
    let Some((next, recurrence)) = next_repeat(remind_at, recurrence, at, next_task_due) else {
        return false;
    };
    reschedule(
        txn,
        record,
        at,
        &[
            ("remindAt", text(&next)),
            ("recurrence", recurrence),
            ("snoozedUntil", Any::Null),
            ("scheduleGeneration", text(&format!("schedule:{id}:{next}"))),
        ],
    );
    true
}

fn occurrence(value: Option<&Any>) -> Result<Option<String>, OperationalMutationRefusal> {
    match value {
        None | Some(Any::Null) => Ok(None),
        value => Ok(Some(timestamp(value)?.to_string())),
    }
}

fn reschedule(txn: &mut TransactionMut, record: &MapRef, at: &str, entries: &[(&str, Any)]) {
    let Some(Any::Map(schedule)) = read_any(txn, record, "schedule") else {
        return;
    };
    let mut schedule = (*schedule).clone();
    schedule.extend(
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone())),
    );
    set(
        txn,
        record,
        &[
            ("schedule", Any::Map(Arc::new(schedule))),
            ("updatedAt", text(at)),
        ],
    );
}

fn next_repeat(
    start: &str,
    recurrence: &Any,
    after: &str,
    next_task_due: &dyn Fn(&str, &str, &str) -> Option<(String, u32)>,
) -> Option<(String, Any)> {
    let Any::Map(recurrence) = recurrence else {
        return None;
    };
    let (next, passed) = next_task_due(
        start,
        &any_json(&Any::Map(recurrence.clone())).to_string(),
        after,
    )?;
    let mut recurrence = (**recurrence).clone();
    if let Some(Any::String(rule)) = recurrence.get("rrule") {
        let rule = rule
            .split(';')
            .map(
                |part| match part.strip_prefix("COUNT=").map(str::parse::<u32>) {
                    Some(Ok(count)) => format!("COUNT={}", count.saturating_sub(passed)),
                    _ => part.to_owned(),
                },
            )
            .collect::<Vec<_>>()
            .join(";");
        recurrence.insert("rrule".into(), text(&rule));
    }
    Some((next, Any::Map(Arc::new(recurrence))))
}

fn set(txn: &mut TransactionMut, map: &MapRef, entries: &[(&str, Any)]) {
    for (key, value) in entries {
        map.insert(txn, *key, value.clone());
    }
}

fn object(entries: &[(&str, Any)]) -> Any {
    Any::Map(Arc::new(
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect::<HashMap<_, _>>(),
    ))
}

fn field<'a>(value: &'a Any, key: &str) -> Option<&'a Any> {
    match value {
        Any::Map(fields) => fields.get(key),
        _ => None,
    }
}

fn non_empty_string(value: Option<&Any>) -> Result<&str, OperationalMutationRefusal> {
    match value {
        Some(Any::String(text)) if js_non_blank(text) => Ok(text),
        _ => Err(OperationalMutationRefusal::InvalidMutation),
    }
}

fn max_len(
    text: &str,
    max: usize,
    refusal: OperationalMutationRefusal,
) -> Result<(), OperationalMutationRefusal> {
    if utf16_len(text) > max {
        Err(refusal)
    } else {
        Ok(())
    }
}

fn identifier(value: Option<&Any>, max: usize) -> Result<String, OperationalMutationRefusal> {
    let text = non_empty_string(value)?;
    max_len(text, max, OperationalMutationRefusal::InvalidMutation)?;
    Ok(text.to_string())
}

fn title(value: Option<&Any>) -> Result<String, OperationalMutationRefusal> {
    let text = non_empty_string(value)?;
    max_len(text, MAX_TITLE, OperationalMutationRefusal::FieldTooLong)?;
    Ok(text.to_string())
}

fn project_id(value: Option<&Any>) -> Result<Any, OperationalMutationRefusal> {
    match value {
        Some(Any::Null) => Ok(Any::Null),
        value => Ok(text(&identifier(value, MAX_IDENTIFIER)?)),
    }
}

fn nullable_string(
    value: Option<&Any>,
    max: usize,
    too_long: OperationalMutationRefusal,
) -> Result<Any, OperationalMutationRefusal> {
    match value {
        Some(Any::Null) => Ok(Any::Null),
        Some(Any::String(text)) => {
            max_len(text, max, too_long)?;
            Ok(Any::String(text.clone()))
        }
        _ => Err(OperationalMutationRefusal::InvalidMutation),
    }
}

fn timestamp(value: Option<&Any>) -> Result<&str, OperationalMutationRefusal> {
    let text = non_empty_string(value)?;
    max_len(
        text,
        MAX_TIMESTAMP,
        OperationalMutationRefusal::InvalidMutation,
    )?;
    if is_timestamp(text) {
        Ok(text)
    } else {
        Err(OperationalMutationRefusal::InvalidMutation)
    }
}

fn assignees(value: Option<&Any>) -> Result<Any, OperationalMutationRefusal> {
    let Some(value) = value else {
        return Ok(Any::Array(Arc::from([])));
    };
    let Any::Array(items) = value else {
        return Err(OperationalMutationRefusal::InvalidMutation);
    };
    let mut seen = std::collections::HashSet::new();
    for item in items.iter() {
        if !seen.insert(identifier(Some(item), MAX_IDENTIFIER)?) {
            return Err(OperationalMutationRefusal::InvalidMutation);
        }
    }
    Ok(value.clone())
}

fn kind_is(value: Option<&Any>, kind: &str) -> bool {
    matches!(value.and_then(|value| field(value, "kind")), Some(Any::String(found)) if &**found == kind)
}

fn task_due(value: Option<&Any>) -> Result<Any, OperationalMutationRefusal> {
    if let Some(Any::Null) = value {
        return Ok(Any::Null);
    }
    if kind_is(value, "at") {
        timestamp(value.and_then(|value| field(value, "at")))?;
    }
    value
        .and_then(parse_task_due)
        .ok_or(OperationalMutationRefusal::InvalidMutation)
}

fn event_schedule(value: Option<&Any>) -> Result<Any, OperationalMutationRefusal> {
    if kind_is(value, "at") {
        let g = |key| value.and_then(|value| field(value, key));
        timestamp(g("startAt"))?;
        if !matches!(g("endAt"), Some(Any::Null)) {
            timestamp(g("endAt"))?;
        }
        nullable_string(
            g("timezone"),
            MAX_TIMEZONE,
            OperationalMutationRefusal::InvalidMutation,
        )?;
    }
    value
        .and_then(parse_event_schedule)
        .ok_or(OperationalMutationRefusal::InvalidMutation)
}

fn recurrence(value: &Any) -> Result<Any, OperationalMutationRefusal> {
    match value {
        Any::Null => Ok(Any::Null),
        Any::String(text) => {
            max_len(
                text,
                MAX_RECURRENCE_JSON,
                OperationalMutationRefusal::InvalidMutation,
            )?;
            parse_json(text).ok_or(OperationalMutationRefusal::InvalidMutation)
        }
        _ => Err(OperationalMutationRefusal::InvalidMutation),
    }
}

fn keys_are(fields: &HashMap<String, Any>, keys: &[&str]) -> bool {
    fields.len() == keys.len() && keys.iter().all(|key| fields.contains_key(*key))
}

fn parse_task_due(value: &Any) -> Option<Any> {
    let Any::Map(fields) = value else { return None };
    match fields.get("kind") {
        Some(Any::String(kind)) if &**kind == "at" && keys_are(fields, &["at", "kind"]) => {
            match fields.get("at") {
                Some(Any::String(at)) if is_timestamp(at) => Some(object(&[
                    ("kind", text("at")),
                    ("at", Any::String(at.clone())),
                ])),
                _ => None,
            }
        }
        Some(Any::String(kind)) if &**kind == "date" && keys_are(fields, &["date", "kind"]) => {
            match fields.get("date") {
                Some(Any::String(date)) if is_local_date(date) => Some(object(&[
                    ("kind", text("date")),
                    ("date", Any::String(date.clone())),
                ])),
                _ => None,
            }
        }
        _ => None,
    }
}

fn parse_event_schedule(value: &Any) -> Option<Any> {
    let Any::Map(fields) = value else { return None };
    let ts = |key: &str| matches!(fields.get(key), Some(Any::String(text)) if is_timestamp(text));
    let date = |key: &str| match fields.get(key) {
        Some(Any::String(text)) if is_local_date(text) => Some(text.clone()),
        _ => None,
    };
    match fields.get("kind") {
        Some(Any::String(kind))
            if &**kind == "at" && keys_are(fields, &["endAt", "kind", "startAt", "timezone"]) =>
        {
            let end_ok = matches!(fields.get("endAt"), Some(Any::Null)) || ts("endAt");
            let zone_ok = matches!(fields.get("timezone"), Some(Any::Null | Any::String(_)));
            (ts("startAt") && end_ok && zone_ok).then(|| {
                object(&[
                    ("kind", text("at")),
                    ("startAt", fields["startAt"].clone()),
                    ("endAt", fields["endAt"].clone()),
                    ("timezone", fields["timezone"].clone()),
                ])
            })
        }
        Some(Any::String(kind))
            if &**kind == "date" && keys_are(fields, &["endDate", "kind", "startDate"]) =>
        {
            let (start, end) = (date("startDate")?, date("endDate")?);
            (*end >= *start).then(|| {
                object(&[
                    ("kind", text("date")),
                    ("startDate", Any::String(start)),
                    ("endDate", Any::String(end)),
                ])
            })
        }
        _ => None,
    }
}

fn project(doc: &Doc) -> OperationalRecords {
    let txn = doc.transact();
    let mut invalid_record_ids = 0;
    let tasks = collection(
        &txn,
        OPERATIONAL_TASK_COLLECTION,
        &mut invalid_record_ids,
        project_task,
    );
    let events = collection(
        &txn,
        OPERATIONAL_EVENT_COLLECTION,
        &mut invalid_record_ids,
        project_event,
    );
    let reminders = collection(
        &txn,
        OPERATIONAL_REMINDER_COLLECTION,
        &mut invalid_record_ids,
        project_reminder,
    );
    let schema_version = match txn
        .get_map(OPERATIONAL_META_COLLECTION)
        .and_then(|meta| meta.get(&txn, "schemaVersion"))
    {
        Some(Out::Any(value)) => js_number(&value)
            .filter(|number| number.is_finite() && number.fract() == 0.0 && *number > 0.0)
            .map_or(SCHEMA_VERSION as u64, |number| number as u64),
        _ => SCHEMA_VERSION as u64,
    };
    OperationalRecords {
        tasks,
        events,
        reminders,
        schema_version,
        invalid_record_ids,
    }
}

fn collection<T, R: ReadTxn>(
    txn: &R,
    name: &str,
    invalid_record_ids: &mut usize,
    project_record: fn(&R, String, &MapRef) -> Option<T>,
) -> Vec<T> {
    let Some(records) = txn.get_map(name) else {
        return vec![];
    };
    let mut entries: Vec<(String, Out)> = records
        .iter(txn)
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    entries.sort_by(|left, right| js_cmp(&left.0, &right.0));
    entries
        .into_iter()
        .filter_map(|(id, value)| {
            let Out::YMap(record) = value else {
                return None;
            };
            if !is_valid_record_id(&id) {
                *invalid_record_ids += 1;
                return None;
            }
            project_record(txn, id, &record)
        })
        .collect()
}

fn usable<R: ReadTxn>(txn: &R, record: &MapRef, fields: &[&str]) -> bool {
    !record.contains_key(txn, "tombstone") && fields.iter().all(|key| record.contains_key(txn, key))
}

fn read_any<R: ReadTxn>(txn: &R, record: &MapRef, key: &str) -> Option<Any> {
    match record.get(txn, key) {
        Some(Out::Any(value)) => Some(as_js_decodes(value)),
        _ => None,
    }
}

fn as_js_decodes(value: Any) -> Any {
    match value {
        Any::Map(fields) => Any::Map(Arc::new(
            fields
                .iter()
                .filter(|(key, _)| key.as_str() != "__proto__")
                .map(|(key, value)| (key.clone(), as_js_decodes(value.clone())))
                .collect(),
        )),
        Any::Array(items) => Any::Array(items.iter().cloned().map(as_js_decodes).collect()),
        value => value,
    }
}

fn read_non_empty_string(value: Option<Any>) -> Option<String> {
    match value {
        Some(Any::String(text)) if js_non_blank(&text) => Some(text.to_string()),
        _ => None,
    }
}

fn read_nullable_string(value: Option<Any>) -> Option<Option<String>> {
    match value {
        Some(Any::Null) => Some(None),
        Some(Any::String(text)) => Some(Some(text.to_string())),
        _ => None,
    }
}

fn read_nullable_identifier(value: Option<Any>) -> Option<Option<String>> {
    match read_nullable_string(value)? {
        Some(text) if !js_non_blank(&text) => None,
        value => Some(value),
    }
}

fn read_timestamp(value: Option<Any>) -> Option<String> {
    match value {
        Some(Any::String(text)) if is_timestamp(&text) => Some(text.to_string()),
        _ => None,
    }
}

fn read_nullable_timestamp(value: Option<Any>) -> Option<Option<String>> {
    if let Some(Any::Null) = value {
        Some(None)
    } else {
        read_timestamp(value).map(Some)
    }
}

fn read_string_array(value: Option<Any>) -> Option<Vec<String>> {
    match value {
        Some(Any::Array(items)) => items
            .iter()
            .map(|item| match item {
                Any::String(text) if js_non_blank(text) => Some(text.to_string()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn read_nullable_due(value: Option<Any>) -> Option<Option<OperationalTaskDue>> {
    match value {
        Some(Any::Null) => Some(None),
        Some(value) => parse_task_due(&value)
            .as_ref()
            .and_then(OperationalTaskDue::from_any)
            .map(Some),
        None => None,
    }
}

fn project_task<R: ReadTxn>(txn: &R, id: String, record: &MapRef) -> Option<OperationalTaskRecord> {
    if !usable(txn, record, &TASK_FIELDS) {
        return None;
    }
    let g = |key| read_any(txn, record, key);
    let source_project_id = read_nullable_identifier(g("sourceProjectId"))?;
    let title = read_non_empty_string(g("title"))?;
    read_nullable_identifier(g("createdBy"))?;
    read_timestamp(g("createdAt"))?;
    let updated_at = read_timestamp(g("updatedAt"))?;
    read_nullable_timestamp(g("archivedAt"))?;
    read_nullable_identifier(g("parentItemId"))?;
    let status = task_status(g("status"))?;
    let priority = read_nullable_string(g("priority"))?;
    let due = read_nullable_due(g("due"))?;
    let due = moved_to(txn, record)
        .map(|at| OperationalTaskDue::At { at })
        .or(due);
    read_nullable_string(g("category"))?;
    let assignee_ids = read_string_array(g("assignedUserIds"))?;
    let recurrence = passthrough_json(record.get(txn, "recurrence"));
    Some(OperationalTaskRecord {
        id,
        source_project_id,
        title,
        status,
        priority,
        due,
        updated_at,
        recurrence,
        assignee_ids,
    })
}

fn moved_to<R: ReadTxn>(txn: &R, record: &MapRef) -> Option<String> {
    read_nullable_timestamp(read_any(txn, record, "snoozedUntil")).flatten()
}

fn project_event<R: ReadTxn>(
    txn: &R,
    id: String,
    record: &MapRef,
) -> Option<OperationalEventRecord> {
    if !usable(txn, record, &EVENT_FIELDS) {
        return None;
    }
    let g = |key| read_any(txn, record, key);
    let source_project_id = read_nullable_identifier(g("sourceProjectId"))?;
    let title = read_non_empty_string(g("title"))?;
    read_nullable_identifier(g("createdBy"))?;
    read_timestamp(g("createdAt"))?;
    let updated_at = read_timestamp(g("updatedAt"))?;
    read_nullable_timestamp(g("archivedAt"))?;
    read_nullable_identifier(g("parentItemId"))?;
    let schedule = g("schedule")
        .and_then(|schedule| parse_event_schedule(&schedule))
        .as_ref()
        .and_then(OperationalEventSchedule::from_any)?;
    let location = read_nullable_string(g("location"))?;
    let assignee_ids = read_string_array(g("participantUserIds"))?;
    let mut recurrence = passthrough_json(record.get(txn, "recurrence"));
    let skipped: Vec<Value> = match record.get(txn, "skipped") {
        Some(Out::YMap(skipped)) => skipped.keys(txn).map(|date| json!(date)).collect(),
        _ => vec![],
    };
    if let (false, Some(fields)) = (skipped.is_empty(), recurrence.as_object_mut()) {
        if let Value::Array(exdates) = fields.entry("exdates").or_insert(json!([])) {
            exdates.extend(skipped);
        }
    }
    Some(OperationalEventRecord {
        id,
        source_project_id,
        title,
        schedule,
        location,
        updated_at,
        recurrence,
        assignee_ids,
    })
}

fn project_reminder<R: ReadTxn>(
    txn: &R,
    id: String,
    record: &MapRef,
) -> Option<OperationalReminderRecord> {
    if !usable(txn, record, &REMINDER_FIELDS) {
        return None;
    }
    let g = |key| read_any(txn, record, key);
    read_nullable_identifier(g("itemId"))?;
    let source_project_id = read_nullable_identifier(g("sourceProjectId"))?;
    let title = read_non_empty_string(g("title"))?;
    read_timestamp(g("createdAt"))?;
    let updated_at = read_timestamp(g("updatedAt"))?;
    let location = read_nullable_string(g("location"))?;
    let schedule = reminder_schedule(g("schedule"))?;
    let assignee_ids = match g("assignedUserIds") {
        None => vec![],
        value => read_string_array(value)?,
    };
    let Some(Out::YMap(lifecycle)) = record.get(txn, "lifecycle") else {
        return None;
    };
    if !["firedAt", "dismissedAt"]
        .iter()
        .all(|key| lifecycle.contains_key(txn, key))
    {
        return None;
    }
    let fired_at = read_nullable_timestamp(read_any(txn, &lifecycle, "firedAt"))?;
    let dismissed_at = read_nullable_timestamp(read_any(txn, &lifecycle, "dismissedAt"))?;
    Some(OperationalReminderRecord {
        id,
        source_project_id,
        title,
        schedule,
        lifecycle: OperationalReminderLifecycle {
            fired_at,
            dismissed_at,
        },
        location,
        updated_at,
        assignee_ids,
    })
}

fn task_status(value: Option<Any>) -> Option<OperationalTaskStatus> {
    let Some(Any::Map(fields)) = value else {
        return None;
    };
    if !fields.contains_key("status") || !fields.contains_key("completedAt") {
        return None;
    }
    let completed_at = read_nullable_timestamp(fields.get("completedAt").cloned())?;
    match (fields.get("status"), completed_at) {
        (Some(Any::String(status)), None) if &**status == "todo" => Some(OperationalTaskStatus {
            status: OperationalTaskState::Todo,
            completed_at: None,
        }),
        (Some(Any::String(status)), Some(completed_at)) if &**status == "done" => {
            Some(OperationalTaskStatus {
                status: OperationalTaskState::Done,
                completed_at: Some(completed_at),
            })
        }
        _ => None,
    }
}

fn reminder_schedule(value: Option<Any>) -> Option<OperationalReminderSchedule> {
    let Some(Any::Map(fields)) = value else {
        return None;
    };
    if ![
        "remindAt",
        "channels",
        "snoozedUntil",
        "recurrence",
        "scheduleGeneration",
    ]
    .iter()
    .all(|key| fields.contains_key(*key))
    {
        return None;
    }
    let remind_at = read_timestamp(fields.get("remindAt").cloned())?;
    let channels = read_string_array(fields.get("channels").cloned())?;
    let snoozed_until = read_nullable_timestamp(fields.get("snoozedUntil").cloned())?;
    let recurrence = json_value(&fields["recurrence"])?;
    let schedule_generation = read_non_empty_string(fields.get("scheduleGeneration").cloned())?;
    Some(OperationalReminderSchedule {
        remind_at,
        channels,
        snoozed_until,
        recurrence,
        schedule_generation,
    })
}

fn json_number(number: f64) -> Value {
    serde_json::Number::from_f64(number).map_or(Value::Null, Value::Number)
}

fn json_value(value: &Any) -> Option<Value> {
    Some(match value {
        Any::Null => Value::Null,
        Any::String(text) => Value::String(text.to_string()),
        Any::Bool(flag) => Value::Bool(*flag),
        Any::Number(Number::Int(number)) if number.abs() <= MAX_LIB0_VAR_INT => json!(number),
        Any::Number(Number::Float(number)) if number.is_finite() => json_number(*number),
        Any::Array(items) => Value::Array(items.iter().map(json_value).collect::<Option<_>>()?),
        Any::Map(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| Some((key.clone(), json_value(value)?)))
                .collect::<Option<_>>()?,
        ),
        Any::Buffer(bytes) => Value::Object(
            bytes
                .iter()
                .enumerate()
                .map(|(index, byte)| (index.to_string(), json!(byte)))
                .collect(),
        ),
        _ => return None,
    })
}

fn passthrough_json(value: Option<Out>) -> Value {
    let Some(Out::Any(value)) = value else {
        return Value::Null;
    };
    any_json(&as_js_decodes(value))
}

fn any_json(value: &Any) -> Value {
    match value {
        Any::Null | Any::Undefined => Value::Null,
        Any::Bool(flag) => Value::Bool(*flag),
        Any::Number(Number::Int(number)) if number.abs() <= MAX_LIB0_VAR_INT => json!(number),
        Any::Number(Number::Int(_)) => Value::Null,
        Any::Number(Number::Float(number)) => json_number(*number),
        Any::String(text) => Value::String(text.to_string()),
        Any::Buffer(bytes) => Value::Object(
            bytes
                .iter()
                .enumerate()
                .map(|(index, byte)| (index.to_string(), json!(byte)))
                .collect(),
        ),
        Any::Array(items) => Value::Array(items.iter().map(any_json).collect()),
        Any::Map(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), any_json(value)))
                .collect(),
        ),
    }
}

fn parse_json(text: &str) -> Option<Any> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut parser = OperationalJsonParser {
        units: &units,
        at: 0,
    };
    parser.whitespace();
    let value = parser.value(0)?;
    parser.whitespace();
    (parser.at == units.len()).then_some(value)
}

fn json_number_any(number: f64) -> Any {
    if number.fract() == 0.0
        && number.abs() <= MAX_LIB0_VAR_INT as f64
        && !(number == 0.0 && number.is_sign_negative())
    {
        Any::Number(Number::Int(number as i64))
    } else {
        Any::Number(Number::Float(number))
    }
}

struct OperationalJsonParser<'a> {
    units: &'a [u16],
    at: usize,
}

impl OperationalJsonParser<'_> {
    fn peek(&self) -> Option<u16> {
        self.units.get(self.at).copied()
    }

    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(0x20 | 0x09 | 0x0A | 0x0D)) {
            self.at += 1;
        }
    }

    fn eat(&mut self, unit: u8) -> bool {
        if self.peek() == Some(unit as u16) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn literal(&mut self, word: &str, value: Any) -> Option<Any> {
        for unit in word.bytes() {
            if !self.eat(unit) {
                return None;
            }
        }
        Some(value)
    }

    fn value(&mut self, depth: usize) -> Option<Any> {
        if depth > 10_000 {
            return None;
        }
        match self.peek()? {
            0x7B => {
                self.at += 1;
                let mut fields = HashMap::new();
                self.whitespace();
                if self.eat(b'}') {
                    return Some(Any::Map(Arc::new(fields)));
                }
                loop {
                    self.whitespace();
                    if self.peek() != Some(b'"' as u16) {
                        return None;
                    }
                    let key = self.string()?;
                    self.whitespace();
                    if !self.eat(b':') {
                        return None;
                    }
                    self.whitespace();
                    let value = self.value(depth + 1)?;
                    fields.insert(key, value);
                    self.whitespace();
                    if self.eat(b'}') {
                        return Some(Any::Map(Arc::new(fields)));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            0x5B => {
                self.at += 1;
                let mut items = Vec::new();
                self.whitespace();
                if self.eat(b']') {
                    return Some(Any::Array(items.into()));
                }
                loop {
                    self.whitespace();
                    items.push(self.value(depth + 1)?);
                    self.whitespace();
                    if self.eat(b']') {
                        return Some(Any::Array(items.into()));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            0x22 => Some(Any::String(self.string()?.into())),
            0x74 => self.literal("true", Any::Bool(true)),
            0x66 => self.literal("false", Any::Bool(false)),
            0x6E => self.literal("null", Any::Null),
            _ => self.number(),
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while matches!(self.peek(), Some(0x30..=0x39)) {
            self.at += 1;
        }
        self.at - start
    }

    fn number(&mut self) -> Option<Any> {
        let start = self.at;
        self.eat(b'-');
        if !self.eat(b'0') {
            if !matches!(self.peek(), Some(0x31..=0x39)) {
                return None;
            }
            self.digits();
        }
        if self.eat(b'.') && self.digits() == 0 {
            return None;
        }
        if self.eat(b'e') || self.eat(b'E') {
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            if self.digits() == 0 {
                return None;
            }
        }
        let text: String = self.units[start..self.at]
            .iter()
            .map(|&unit| char::from(unit as u8))
            .collect();
        let Ok(number) = text.parse::<f64>() else {
            return None;
        };
        Some(json_number_any(number))
    }

    fn string(&mut self) -> Option<String> {
        self.at += 1;
        let mut out: Vec<u16> = Vec::new();
        loop {
            let unit = self.peek()?;
            self.at += 1;
            match unit {
                0x22 => break,
                0x5C => {
                    let escaped = self.peek()?;
                    self.at += 1;
                    out.push(match escaped {
                        0x22 | 0x5C | 0x2F => escaped,
                        0x62 => 8,
                        0x66 => 12,
                        0x6E => 10,
                        0x72 => 13,
                        0x74 => 9,
                        0x75 => {
                            let hex = self.units.get(self.at..self.at + 4)?;
                            let value = hex.iter().try_fold(0_u16, |value, &unit| {
                                let digit = char::from_u32(u32::from(unit))?.to_digit(16)?;
                                Some(value * 16 + digit as u16)
                            })?;
                            self.at += 4;
                            value
                        }
                        _ => return None,
                    });
                }
                0..=0x1F => return None,
                _ => out.push(unit),
            }
        }
        Some(String::from_utf16_lossy(&out))
    }
}
