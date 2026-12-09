use std::collections::BTreeMap;

use chrono::{
    DateTime, Datelike, Duration, NaiveDate, NaiveTime, SecondsFormat, TimeZone, Timelike, Utc,
};
use facets_runtime::FacetsRuntime;
use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    load_space_operational_surfaces, CaptureTaskDueDto, QuerySpaceOperationalSurfacesRequestDto,
    SpaceOperationalAssigneeDto, SpaceOperationalEventDto, SpaceOperationalEventScheduleDto,
    SpaceOperationalRecordsDto, SpaceOperationalReminderDto, SpaceOperationalSurfaceDto,
    SpaceOperationalTaskDto, SpaceOperationalTaskStateDto,
};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalDayRangeDto {
    Today,
    Week { of: Option<String> },
    Records,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalDayRequestDto {
    pub space_ids: Vec<SpaceId>,
    pub device_time_zone: String,
    pub range: SpaceOperationalDayRangeDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalDayItemKindDto {
    Event,
    Task,
    Reminder,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalItemStateDto {
    Todo,
    Done,
    Scheduled,
    Fired,
    Dismissed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceOperationalRelativeDayDto {
    Yesterday,
    Today,
    Tomorrow,
    Other,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalDayItemDto {
    pub id: String,
    pub record_id: String,
    pub space_id: SpaceId,
    pub kind: SpaceOperationalDayItemKindDto,
    pub title: String,
    pub at: Option<String>,
    pub ends_at: Option<String>,
    pub source_project_id: Option<String>,
    pub state: SpaceOperationalItemStateDto,
    pub open: bool,
    pub upcoming: bool,
    pub overdue: bool,
    pub backlog: bool,
    pub priority: Option<String>,
    pub location: Option<String>,
    pub repeats: Option<String>,
    pub occurrence: Option<String>,
    pub assignees: Vec<SpaceOperationalAssigneeDto>,
    pub for_me: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalDateDto {
    pub date: String,
    pub starts_at: String,
    pub ends_at: String,
    pub relative: SpaceOperationalRelativeDayDto,
    pub items: Vec<SpaceOperationalDayItemDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalOpenTodayDto {
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub count: u32,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceOperationalDaysDto {
    pub today: String,
    pub time_zone: String,
    pub days: Vec<SpaceOperationalDateDto>,
    pub undated: Vec<SpaceOperationalDayItemDto>,
    pub overdue: Vec<SpaceOperationalDateDto>,
    pub open_today: Vec<SpaceOperationalOpenTodayDto>,
    pub previous: String,
    pub next: String,
    pub unreadable_spaces: u32,
    pub capture_space_id: Option<SpaceId>,
    pub next_hour: String,
    pub changes_at: String,
}

pub fn load_space_operational_day(
    runtime: &FacetsRuntime,
    request: SpaceOperationalDayRequestDto,
) -> SpaceOperationalDaysDto {
    let (time_zone, week_start) = match runtime.query_account_settings() {
        Ok(settings) => (
            settings.effective_time_zone(&request.device_time_zone),
            settings.capture_settings().week_start,
        ),
        Err(error) => {
            drop(error);
            (request.device_time_zone, chrono::Weekday::Mon)
        }
    };
    let zone: chrono_tz::Tz = time_zone.parse().unwrap_or(chrono_tz::UTC);
    let now: DateTime<Utc> = facets_clock_entropy::wall_now().into();
    let clock = DayReading {
        runtime,
        zone,
        now,
        today: now.with_timezone(&zone).date_naive(),
    };
    let surfaces = load_space_operational_surfaces(
        runtime,
        QuerySpaceOperationalSurfacesRequestDto {
            space_ids: request.space_ids,
        },
    )
    .surfaces;
    let mut overdue = Vec::new();
    let mut open_today = Vec::new();
    let (first, length, days, undated) = match request.range {
        SpaceOperationalDayRangeDto::Today => {
            overdue = clock
                .records(&surfaces)
                .0
                .into_iter()
                .filter(|day| day.date < text(clock.today))
                .filter_map(|mut day| {
                    day.items.retain(|item| item.overdue);
                    (!day.items.is_empty()).then_some(day)
                })
                .collect();
            let today = clock.occurrences(clock.today, 1, &surfaces);
            open_today = count_open_today(&surfaces, &today);
            (clock.today, 1, today, Vec::new())
        }
        SpaceOperationalDayRangeDto::Week { of } => {
            let anchor = of
                .as_deref()
                .and_then(|of| {
                    if of.len() == 10 {
                        date(runtime, of)
                    } else {
                        instant(runtime, of).map(|at| at.with_timezone(&zone).date_naive())
                    }
                })
                .unwrap_or(clock.today);
            let offset = (anchor.weekday().num_days_from_monday() + 7
                - week_start.num_days_from_monday())
                % 7;
            let first = anchor - Duration::days(i64::from(offset));
            (first, 7, clock.occurrences(first, 7, &surfaces), Vec::new())
        }
        SpaceOperationalDayRangeDto::Records => {
            let (days, undated) = clock.records(&surfaces);
            (clock.today, 1, days, undated)
        }
    };
    let local = now.with_timezone(&zone).naive_local();
    let next_hour = local
        .date()
        .and_hms_opt(local.hour(), 0, 0)
        .and_then(|hour| {
            zone.from_local_datetime(&(hour + Duration::hours(1)))
                .earliest()
        })
        .map_or(now + Duration::hours(1), |at| at.with_timezone(&Utc));
    let changes_at = days
        .iter()
        .chain(&overdue)
        .flat_map(|day| &day.items)
        .flat_map(|item| [&item.at, &item.ends_at])
        .flatten()
        .filter_map(|at| instant(runtime, at))
        .filter(|at| *at > now)
        .chain([Day::of(clock.today, zone).end])
        .fold(next_hour, DateTime::min);
    if let Ok(at_unix_ms) = u64::try_from(changes_at.timestamp_millis()) {
        runtime.sync_service_host().note_read_change_at(at_unix_ms);
    }
    SpaceOperationalDaysDto {
        next_hour: next_hour.to_rfc3339_opts(SecondsFormat::Millis, true),
        changes_at: changes_at.to_rfc3339_opts(SecondsFormat::Millis, true),
        today: text(clock.today),
        time_zone,
        days,
        undated,
        overdue,
        open_today,
        previous: text(first - Duration::days(1)),
        next: text(first + Duration::days(length)),
        unreadable_spaces: surfaces
            .iter()
            .filter(|surface| surface.records.is_none())
            .count()
            .try_into()
            .unwrap_or(u32::MAX),
        capture_space_id: match runtime.shared_surfaces().capture_default_space() {
            Ok(space_id) => space_id,
            Err(unreadable) => {
                runtime
                    .runtime_diagnostics_recorder()
                    .record_store_access_error_causes(
                        facets_runtime::RuntimeDiagnosticStage::LOCAL_STORE,
                        &unreadable,
                    );
                None
            }
        },
    }
}

fn count_open_today(
    surfaces: &[SpaceOperationalSurfaceDto],
    today: &[SpaceOperationalDateDto],
) -> Vec<SpaceOperationalOpenTodayDto> {
    let mut counts: BTreeMap<(SpaceId, Option<String>), u32> = surfaces
        .iter()
        .filter(|surface| surface.records.is_some())
        .map(|surface| ((surface.space_id.clone(), None), 0))
        .collect();
    for item in today
        .iter()
        .flat_map(|day| &day.items)
        .filter(|item| item.open)
    {
        for project in std::iter::once(None).chain(item.source_project_id.clone().map(Some)) {
            *counts.entry((item.space_id.clone(), project)).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(
            |((space_id, source_project_id), count)| SpaceOperationalOpenTodayDto {
                space_id,
                source_project_id,
                count,
            },
        )
        .collect()
}

fn text(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

struct DayReading<'a> {
    runtime: &'a FacetsRuntime,
    zone: chrono_tz::Tz,
    now: DateTime<Utc>,
    today: NaiveDate,
}

impl DayReading<'_> {
    fn reminder_at(&self, reminder: &SpaceOperationalReminderDto) -> (Option<DateTime<Utc>>, bool) {
        let at = instant(self.runtime, &alert_text(reminder));
        let overdue =
            reminder.lifecycle.dismissed_at.is_none() && at.is_some_and(|at| at < self.now);
        (at, overdue)
    }

    fn on(
        &self,
        date: NaiveDate,
        items: Vec<SpaceOperationalDayItemDto>,
    ) -> SpaceOperationalDateDto {
        let relative = match (date - self.today).num_days() {
            -1 => SpaceOperationalRelativeDayDto::Yesterday,
            0 => SpaceOperationalRelativeDayDto::Today,
            1 => SpaceOperationalRelativeDayDto::Tomorrow,
            _ => SpaceOperationalRelativeDayDto::Other,
        };
        let day = Day::of(date, self.zone);
        SpaceOperationalDateDto {
            date: text(date),
            starts_at: day.start.to_rfc3339_opts(SecondsFormat::Millis, true),
            ends_at: day.end.to_rfc3339_opts(SecondsFormat::Millis, true),
            relative,
            items,
        }
    }

    fn occurrences(
        &self,
        first: NaiveDate,
        length: i64,
        surfaces: &[SpaceOperationalSurfaceDto],
    ) -> Vec<SpaceOperationalDateDto> {
        (0..length)
            .map(|index| {
                let day = Day::of(first + Duration::days(index), self.zone);
                let mut items = Vec::new();
                for surface in surfaces {
                    if let Some(records) = &surface.records {
                        day.collect(self, &surface.space_id, records, &mut items);
                    }
                }
                items
                    .sort_by(|left, right| (left.0, &left.1.title).cmp(&(right.0, &right.1.title)));
                self.on(day.date, items.into_iter().map(|(_, item)| item).collect())
            })
            .collect()
    }

    fn records(
        &self,
        surfaces: &[SpaceOperationalSurfaceDto],
    ) -> (
        Vec<SpaceOperationalDateDto>,
        Vec<SpaceOperationalDayItemDto>,
    ) {
        let runtime = self.runtime;
        let mut dated =
            BTreeMap::<NaiveDate, Vec<(DateTime<Utc>, SpaceOperationalDayItemDto)>>::new();
        let mut undated = Vec::new();
        for surface in surfaces {
            let Some(records) = &surface.records else {
                continue;
            };
            let mut place = |record: Record<'_>, start: Option<Start>, occurrence| {
                let at = match start {
                    Some(Start::At(at)) => Some(at),
                    _ => None,
                };
                let on = match start {
                    Some(Start::At(at)) => Some(at.with_timezone(&self.zone).date_naive()),
                    Some(Start::On(on)) => Some(on),
                    None => None,
                };
                let item = record.item(
                    self,
                    &surface.space_id,
                    record.id.to_owned(),
                    at,
                    on,
                    occurrence,
                );
                match on {
                    Some(on) => dated
                        .entry(on)
                        .or_default()
                        .push((at.unwrap_or_else(|| Day::of(on, self.zone).start), item)),
                    None => undated.push(item),
                }
            };
            for task in &records.tasks {
                let start = match &task.due {
                    Some(CaptureTaskDueDto::At { at }) => instant(runtime, at).map(Start::At),
                    Some(CaptureTaskDueDto::Date { date: due }) => {
                        date(runtime, due).map(Start::On)
                    }
                    None => None,
                };
                place(Record::task(task), start, task_occurrence(task));
            }
            for event in &records.events {
                let span = event_span(runtime, event);
                let rule = recurrence(&event.recurrence);
                let next = |first: &str, after: String| {
                    let next = rule.as_deref().and_then(|rule| {
                        read(
                            runtime,
                            runtime.background().next_task_due(first, rule, &after),
                        )
                    });
                    next.flatten().map(|(next, _)| next)
                };
                let kept = |found: Option<bool>| rule.is_none() || found == Some(true);
                let background = runtime.background();
                let start = match &event.schedule {
                    SpaceOperationalEventScheduleDto::At { start_at, .. } => {
                        instant(runtime, start_at).map(|first| {
                            let window = first + Duration::milliseconds(1);
                            if first + span > self.now
                                && kept(
                                    read(
                                        runtime,
                                        background.occurrences_between(
                                            start_at,
                                            rule.as_deref(),
                                            first,
                                            window,
                                        ),
                                    )
                                    .map(|found| !found.is_empty()),
                                )
                            {
                                return Start::At(first);
                            }
                            let after =
                                (self.now - span).to_rfc3339_opts(SecondsFormat::Millis, true);
                            Start::At(
                                next(start_at, after)
                                    .and_then(|next| instant(runtime, &next))
                                    .unwrap_or(first),
                            )
                        })
                    }
                    SpaceOperationalEventScheduleDto::Date {
                        start_date,
                        end_date,
                    } => date(runtime, start_date).map(|first| {
                        let days = date(runtime, end_date)
                            .map_or(Duration::zero(), |end| (end - first).max(Duration::zero()));
                        let found = rule.as_deref().and_then(|rule| {
                            read(runtime, background.dates_between(first, rule, first, first))
                        });
                        let found = found.map(|found| !found.is_empty());
                        if first + days >= self.today && kept(found) {
                            return Start::On(first);
                        }
                        let after = text(self.today - days - Duration::days(1));
                        Start::On(
                            next(start_date, after)
                                .and_then(|next| date(runtime, &next))
                                .unwrap_or(first),
                        )
                    }),
                };
                let ahead = match &event.schedule {
                    SpaceOperationalEventScheduleDto::At { start_at, .. } => next(
                        start_at,
                        self.now.to_rfc3339_opts(SecondsFormat::Millis, true),
                    ),
                    SpaceOperationalEventScheduleDto::Date { start_date, .. } => {
                        next(start_date, text(self.today - Duration::days(1)))
                    }
                }
                .is_some();
                place(Record::event(event, span, ahead), start, None);
            }
            for reminder in &records.reminders {
                let (at, overdue) = self.reminder_at(reminder);
                place(
                    Record::reminder(reminder, at.filter(|_| overdue)),
                    at.map(Start::At),
                    Some(alert_text(reminder)),
                );
            }
        }
        undated.sort_by(|left: &SpaceOperationalDayItemDto, right| {
            (&left.title, &left.id).cmp(&(&right.title, &right.id))
        });
        let days = dated
            .into_iter()
            .map(|(date, mut items)| {
                items.sort_by(|left, right| {
                    (left.0, &left.1.title, &left.1.id).cmp(&(right.0, &right.1.title, &right.1.id))
                });
                self.on(date, items.into_iter().map(|(_, item)| item).collect())
            })
            .collect();
        (days, undated)
    }
}

#[derive(Clone, Copy)]
enum Start {
    At(DateTime<Utc>),
    On(NaiveDate),
}

struct Record<'a> {
    kind: SpaceOperationalDayItemKindDto,
    id: &'a str,
    source_project_id: &'a Option<String>,
    title: &'a str,
    state: SpaceOperationalItemStateDto,
    priority: &'a Option<String>,
    location: &'a Option<String>,
    recurrence: &'a Value,
    overdue_at: Option<DateTime<Utc>>,
    span: Option<Duration>,
    ahead: bool,
    assignees: &'a [SpaceOperationalAssigneeDto],
    for_me: bool,
}

impl<'a> Record<'a> {
    fn task(task: &'a SpaceOperationalTaskDto) -> Self {
        Self {
            kind: SpaceOperationalDayItemKindDto::Task,
            id: &task.id,
            source_project_id: &task.source_project_id,
            title: &task.title,
            state: match task.status.status {
                SpaceOperationalTaskStateDto::Todo => SpaceOperationalItemStateDto::Todo,
                SpaceOperationalTaskStateDto::Done => SpaceOperationalItemStateDto::Done,
            },
            priority: &task.priority,
            location: &None,
            recurrence: &task.recurrence,
            overdue_at: None,
            span: None,
            ahead: false,
            assignees: &task.assignees,
            for_me: task.for_me,
        }
    }

    fn event(event: &'a SpaceOperationalEventDto, span: Duration, ahead: bool) -> Self {
        Self {
            kind: SpaceOperationalDayItemKindDto::Event,
            id: &event.id,
            source_project_id: &event.source_project_id,
            title: &event.title,
            state: SpaceOperationalItemStateDto::Scheduled,
            priority: &None,
            location: &event.location,
            recurrence: &event.recurrence,
            overdue_at: None,
            span: Some(span),
            ahead,
            assignees: &event.assignees,
            for_me: event.for_me,
        }
    }

    fn reminder(
        reminder: &'a SpaceOperationalReminderDto,
        overdue_at: Option<DateTime<Utc>>,
    ) -> Self {
        Self {
            kind: SpaceOperationalDayItemKindDto::Reminder,
            id: &reminder.id,
            source_project_id: &reminder.source_project_id,
            title: &reminder.title,
            state: if reminder.lifecycle.dismissed_at.is_some() {
                SpaceOperationalItemStateDto::Dismissed
            } else if reminder.lifecycle.fired_at.is_some() {
                SpaceOperationalItemStateDto::Fired
            } else {
                SpaceOperationalItemStateDto::Scheduled
            },
            priority: &None,
            location: &reminder.location,
            recurrence: &reminder.schedule.recurrence,
            overdue_at,
            span: None,
            ahead: false,
            assignees: &reminder.assignees,
            for_me: reminder.for_me,
        }
    }

    fn item(
        &self,
        clock: &DayReading<'_>,
        space_id: &SpaceId,
        id: String,
        at: Option<DateTime<Utc>>,
        on: Option<NaiveDate>,
        occurrence: Option<String>,
    ) -> SpaceOperationalDayItemDto {
        let on_day = |at: &DateTime<Utc>| on == Some(at.with_timezone(&clock.zone).date_naive());
        let starts = at.filter(on_day);
        let overdue = match self.kind {
            SpaceOperationalDayItemKindDto::Task => {
                self.state == SpaceOperationalItemStateDto::Todo
                    && at.map_or_else(
                        || on.is_some_and(|on| on < clock.today),
                        |at| at < clock.now,
                    )
            }
            SpaceOperationalDayItemKindDto::Reminder => at.is_some() && at == self.overdue_at,
            SpaceOperationalDayItemKindDto::Event => false,
        };
        SpaceOperationalDayItemDto {
            id: format!("{space_id}.{id}"),
            record_id: self.id.to_owned(),
            space_id: space_id.clone(),
            kind: self.kind,
            title: self.title.to_owned(),
            at: starts.map(|at| at.to_rfc3339_opts(SecondsFormat::Millis, true)),
            ends_at: at
                .zip(self.span)
                .map(|(at, span)| at + span)
                .filter(|end| starts.is_some() || on_day(end))
                .map(|end| end.to_rfc3339_opts(SecondsFormat::Millis, true)),
            source_project_id: self.source_project_id.clone(),
            state: self.state,
            open: matches!(
                self.state,
                SpaceOperationalItemStateDto::Todo | SpaceOperationalItemStateDto::Scheduled
            ),
            upcoming: self.ahead
                || at.map_or_else(
                    || on.is_some_and(|on| on >= clock.today),
                    |at| at >= clock.now,
                ),
            overdue,
            backlog: overdue
                || (self.kind == SpaceOperationalDayItemKindDto::Task
                    && self.state == SpaceOperationalItemStateDto::Todo
                    && at.is_none()
                    && on == Some(clock.today)),
            priority: self.priority.clone(),
            location: self.location.clone(),
            repeats: self
                .recurrence
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_owned),
            occurrence,
            assignees: self.assignees.to_vec(),
            for_me: self.for_me,
        }
    }
}

struct Day {
    date: NaiveDate,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

impl Day {
    fn of(date: NaiveDate, zone: chrono_tz::Tz) -> Self {
        let midnight = |date: NaiveDate| {
            (0..24)
                .find_map(|hour| {
                    zone.from_local_datetime(&date.and_time(NaiveTime::MIN + Duration::hours(hour)))
                        .earliest()
                })
                .map_or_else(
                    || Utc.from_utc_datetime(&date.and_time(NaiveTime::MIN)),
                    |start| start.with_timezone(&Utc),
                )
        };
        Self {
            date,
            start: midnight(date),
            end: midnight(date + Duration::days(1)),
        }
    }

    fn collect(
        &self,
        clock: &DayReading<'_>,
        space_id: &SpaceId,
        records: &SpaceOperationalRecordsDto,
        items: &mut Vec<(DateTime<Utc>, SpaceOperationalDayItemDto)>,
    ) {
        let runtime = clock.runtime;
        let mut push = |record: Record<'_>, id: String, at: Option<DateTime<Utc>>, occurrence| {
            items.push((
                at.unwrap_or(self.start),
                record.item(clock, space_id, id, at, Some(self.date), occurrence),
            ));
        };
        for event in &records.events {
            let recurrence = recurrence(&event.recurrence);
            match &event.schedule {
                SpaceOperationalEventScheduleDto::At { start_at, .. } => {
                    let span = event_span(runtime, event);
                    for from in
                        self.instants(runtime, start_at, recurrence.as_deref(), self.start - span)
                    {
                        if from >= self.start || from + span > self.start {
                            push(
                                Record::event(event, span, false),
                                format!("{}@{}", event.id, from.timestamp_millis()),
                                Some(from),
                                recurrence
                                    .as_ref()
                                    .map(|_| from.to_rfc3339_opts(SecondsFormat::Millis, true)),
                            );
                        }
                    }
                }
                SpaceOperationalEventScheduleDto::Date {
                    start_date,
                    end_date,
                } => {
                    let (Some(start), Some(end)) =
                        (date(runtime, start_date), date(runtime, end_date))
                    else {
                        continue;
                    };
                    let span = (end - start).max(Duration::zero());
                    for from in self.dates(runtime, start, recurrence.as_deref(), self.date - span)
                    {
                        push(
                            Record::event(event, Duration::zero(), false),
                            format!("{}@{from}", event.id),
                            None,
                            recurrence.as_ref().map(|_| text(from)),
                        );
                    }
                }
            }
        }
        for task in &records.tasks {
            if task.status.status != SpaceOperationalTaskStateDto::Todo {
                continue;
            }
            let due = match &task.due {
                Some(CaptureTaskDueDto::At { at }) => instant(runtime, at)
                    .filter(|at| (self.start..self.end).contains(at))
                    .map(Some),
                Some(CaptureTaskDueDto::Date { date: due }) => {
                    (date(runtime, due) == Some(self.date)).then_some(None)
                }
                None => None,
            };
            if let Some(at) = due {
                push(
                    Record::task(task),
                    task.id.clone(),
                    at,
                    task_occurrence(task),
                );
            }
        }
        for reminder in &records.reminders {
            if reminder.lifecycle.dismissed_at.is_some() {
                continue;
            }
            let (alert, overdue) = clock.reminder_at(reminder);
            let recurrence = recurrence(&reminder.schedule.recurrence);
            let series = self.instants(
                runtime,
                &reminder.schedule.remind_at,
                recurrence.as_deref(),
                self.start,
            );
            for at in series
                .into_iter()
                .filter(|at| !overdue && alert.is_some_and(|alert| *at > alert))
                .chain(alert.filter(|at| (self.start..self.end).contains(at)))
            {
                push(
                    Record::reminder(reminder, alert.filter(|_| overdue)),
                    format!("{}@{}", reminder.id, at.timestamp_millis()),
                    Some(at),
                    Some(alert_text(reminder)),
                );
            }
        }
    }

    fn instants(
        &self,
        runtime: &FacetsRuntime,
        start: &str,
        recurrence: Option<&str>,
        from: DateTime<Utc>,
    ) -> Vec<DateTime<Utc>> {
        let background = runtime.background();
        read(
            runtime,
            background.occurrences_between(start, recurrence, from, self.end),
        )
        .or_else(|| {
            recurrence.and_then(|_| {
                read(
                    runtime,
                    background.occurrences_between(start, None, from, self.end),
                )
            })
        })
        .unwrap_or_default()
    }

    fn dates(
        &self,
        runtime: &FacetsRuntime,
        start: NaiveDate,
        recurrence: Option<&str>,
        from: NaiveDate,
    ) -> Vec<NaiveDate> {
        recurrence
            .and_then(|recurrence| {
                read(
                    runtime,
                    runtime
                        .background()
                        .dates_between(start, recurrence, from, self.date),
                )
            })
            .unwrap_or_else(|| {
                (from..=self.date)
                    .contains(&start)
                    .then_some(start)
                    .into_iter()
                    .collect()
            })
    }
}

fn event_span(runtime: &FacetsRuntime, event: &SpaceOperationalEventDto) -> Duration {
    match &event.schedule {
        SpaceOperationalEventScheduleDto::At {
            start_at,
            end_at: Some(end_at),
            ..
        } => instant(runtime, start_at)
            .zip(instant(runtime, end_at))
            .map_or(Duration::zero(), |(start, end)| {
                (end - start).max(Duration::zero())
            }),
        _ => Duration::zero(),
    }
}

fn task_occurrence(task: &SpaceOperationalTaskDto) -> Option<String> {
    match (&task.due, task.recurrence.is_null()) {
        (
            Some(CaptureTaskDueDto::At { at: due } | CaptureTaskDueDto::Date { date: due }),
            false,
        ) => Some(due.clone()),
        _ => None,
    }
}

fn recurrence(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| value.to_string())
}

fn instant(runtime: &FacetsRuntime, text: &str) -> Option<DateTime<Utc>> {
    read(runtime, runtime.background().schedule_instant(text))
}

fn date(runtime: &FacetsRuntime, text: &str) -> Option<NaiveDate> {
    read(runtime, runtime.background().schedule_date(text))
}

fn read<T>(runtime: &FacetsRuntime, value: Result<T, facets_store::StoreError>) -> Option<T> {
    match value {
        Ok(value) => Some(value),
        Err(unreadable) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_store_error_causes(
                    facets_runtime::RuntimeDiagnosticStage::LOCAL_STORE,
                    &unreadable,
                );
            None
        }
    }
}

fn alert_text(reminder: &SpaceOperationalReminderDto) -> String {
    reminder
        .schedule
        .snoozed_until
        .clone()
        .unwrap_or_else(|| reminder.schedule.remind_at.clone())
}
