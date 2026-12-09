use chrono::{
    DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveDateTime, SecondsFormat, Utc,
};
use kalandar_dates::capture::{
    resolve_phrase, to_instant, CaptureKind, Context, LineResolution, Moment, PreviewMoment,
    PreviewSchedule, Role, Settings, Warning, WarningCode,
};
use kalandar_dates::chrono_tz::Tz;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureScheduleError {
    TimestampRequired,
    TimestampInvalid,
    TextNotUnderstood,
    DateParse(DateParseFailure),
    Rfc3339Probe(DateParseFailure),
    PreviewTaskDate(DateParseFailure),
    PreviewReminderLocal(DateParseFailure),
    TimezoneUnknown,
    UtcYearOutOfRange,
    DateYearOutOfRange,
    EventEndBeforeStart,
    WallClockDstGap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateParseFailure {
    OutOfRange,
    Impossible,
    NotEnough,
    Invalid,
    TooShort,
    TooLong,
    BadFormat,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureTaskDue {
    At(String),
    Date(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEventSchedule {
    At {
        start_at: String,
        end_at: Option<String>,
    },
    Date {
        start_date: String,
        end_date: String,
    },
}

enum ResolvedSchedule {
    Instant(DateTime<FixedOffset>),
    AllDay {
        moment: Moment,
        end_date: Option<NaiveDate>,
        notify_at: Option<NaiveDateTime>,
        context: Context,
    },
}

const REFUSED_SCHEDULE_WARNINGS: [WarningCode; 3] = [
    WarningCode::Unparsed,
    WarningCode::MultipleItems,
    WarningCode::DstGapShifted,
];

pub fn resolve_task_due(
    due_at: Option<&str>,
    due_date: Option<&str>,
    date_text: Option<&str>,
    time_text: Option<&str>,
    now_iso: Option<&str>,
    timezone: &str,
    settings: &Settings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<Option<CaptureTaskDue>, CaptureScheduleError> {
    if let Some(due_date) = due_date.filter(|value| has_text(value)) {
        parse_timezone(timezone)?;
        if due_at.is_some_and(has_text) {
            return Err(CaptureScheduleError::TimestampInvalid);
        }
        return parse_date(due_date, observe_schedule_failure)
            .and_then(|value| format_date(value, observe_schedule_failure))
            .map(|date| Some(CaptureTaskDue::Date(date)));
    }
    if !(due_at.is_some_and(has_text)
        || date_text.is_some_and(has_text)
        || time_text.is_some_and(has_text))
    {
        parse_timezone(timezone)?;
        return Ok(None);
    }
    let due = match resolve_schedule(
        (Role::DueDate, CaptureKind::Task),
        due_at,
        date_text,
        time_text,
        now_iso,
        timezone,
        settings,
        observe_schedule_failure,
    )? {
        ResolvedSchedule::Instant(instant) => {
            CaptureTaskDue::At(format_utc(instant, observe_schedule_failure)?)
        }
        ResolvedSchedule::AllDay { moment, .. } => {
            CaptureTaskDue::Date(format_date(moment.date, observe_schedule_failure)?)
        }
    };
    Ok(Some(due))
}

pub fn resolve_event_schedule(
    start_at: Option<&str>,
    start_date: Option<&str>,
    end_date: Option<&str>,
    date_text: Option<&str>,
    time_text: Option<&str>,
    now_iso: Option<&str>,
    timezone: &str,
    settings: &Settings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<CaptureEventSchedule, CaptureScheduleError> {
    if let Some(start_date) = start_date.filter(|value| has_text(value)) {
        parse_timezone(timezone)?;
        if start_at.is_some_and(has_text) {
            return Err(CaptureScheduleError::TimestampInvalid);
        }
        let start = parse_date(start_date, observe_schedule_failure)?;
        let end = end_date
            .filter(|value| has_text(value))
            .map(|value| parse_date(value, observe_schedule_failure))
            .transpose()?;
        return all_day_event(start, end, observe_schedule_failure);
    }
    match resolve_schedule(
        (Role::EventStart, CaptureKind::CalendarEvent),
        start_at,
        date_text,
        time_text,
        now_iso,
        timezone,
        settings,
        observe_schedule_failure,
    )? {
        ResolvedSchedule::Instant(instant) => Ok(CaptureEventSchedule::At {
            start_at: format_utc(instant, observe_schedule_failure)?,
            end_at: None,
        }),
        ResolvedSchedule::AllDay {
            moment, end_date, ..
        } => all_day_event(moment.date, end_date, observe_schedule_failure),
    }
}

pub fn resolve_reminder_trigger(
    remind_at: Option<&str>,
    remind_at_text: Option<&str>,
    now_iso: Option<&str>,
    timezone: &str,
    settings: &Settings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<String, CaptureScheduleError> {
    let instant = match resolve_schedule(
        (Role::Trigger, CaptureKind::Reminder),
        remind_at,
        remind_at_text,
        None,
        now_iso,
        timezone,
        settings,
        observe_schedule_failure,
    )? {
        ResolvedSchedule::Instant(instant) => instant,
        ResolvedSchedule::AllDay {
            moment,
            notify_at,
            context,
            ..
        } => all_day_notification_instant(&moment, notify_at, &context, observe_schedule_failure)?,
    };
    format_utc(instant, observe_schedule_failure)
}

fn all_day_event(
    start: NaiveDate,
    end: Option<NaiveDate>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<CaptureEventSchedule, CaptureScheduleError> {
    let end = end.unwrap_or(start);
    if end < start {
        observe_schedule_failure(CaptureScheduleError::EventEndBeforeStart);
        return Err(CaptureScheduleError::TimestampInvalid);
    }
    Ok(CaptureEventSchedule::Date {
        start_date: format_date(start, observe_schedule_failure)?,
        end_date: format_date(end, observe_schedule_failure)?,
    })
}

fn parse_date(
    value: &str,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<NaiveDate, CaptureScheduleError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|diagnostic_discard_error| {
        observe_schedule_failure(CaptureScheduleError::DateParse(
            diagnostic_discard_error.kind().into(),
        ));
        CaptureScheduleError::TimestampInvalid
    })
}

fn resolve_schedule(
    (role, capture_kind): (Role, CaptureKind),
    timestamp: Option<&str>,
    date_text: Option<&str>,
    time_text: Option<&str>,
    now_iso: Option<&str>,
    timezone: &str,
    settings: &Settings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<ResolvedSchedule, CaptureScheduleError> {
    let zone = parse_timezone(timezone)?;
    if let Some(timestamp) = timestamp.filter(|value| has_text(value)) {
        return parse_rfc3339(timestamp.trim(), observe_schedule_failure)
            .ok_or(CaptureScheduleError::TimestampInvalid)
            .map(ResolvedSchedule::Instant);
    }

    let parts = [date_text, time_text]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Err(CaptureScheduleError::TimestampRequired);
    }
    let phrase = parts.join(" ");
    if let Some(instant) = parse_rfc3339(&phrase, observe_schedule_failure) {
        return Ok(ResolvedSchedule::Instant(instant));
    }
    let context = Context::new(now_from_request(now_iso, observe_schedule_failure)?, zone)
        .with_settings(settings.clone());
    for part in &parts {
        accepted_moment(resolve_phrase(part, role, capture_kind, &context))?;
    }
    if let Some(time_text) = time_text.map(str::trim).filter(|text| !text.is_empty()) {
        accepted_moment(resolve_phrase(time_text, role, capture_kind, &context))?
            .time
            .ok_or(CaptureScheduleError::TextNotUnderstood)?;
    }
    let resolution = resolve_phrase(&phrase, role, capture_kind, &context);
    let notify_at = resolution.notify_at;
    let end_date = resolution
        .end
        .as_ref()
        .filter(|end| end.all_day)
        .map(|end| end.date);
    let moment = accepted_moment(resolution)?;
    Ok(match moment.instant {
        Some(instant) => ResolvedSchedule::Instant(instant),
        None => ResolvedSchedule::AllDay {
            moment,
            end_date,
            notify_at,
            context,
        },
    })
}

pub fn resolve_event_end(
    end_at: Option<&str>,
    end_time_text: Option<&str>,
    duration_minutes: Option<u32>,
    start_at: &str,
    timezone: &str,
    settings: &Settings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<Option<String>, CaptureScheduleError> {
    let zone = parse_timezone(timezone)?;
    if let Some(end_at) = end_at.filter(|value| has_text(value)) {
        return parse_rfc3339(end_at.trim(), observe_schedule_failure)
            .ok_or(CaptureScheduleError::TimestampInvalid)
            .and_then(|value| format_utc(value, observe_schedule_failure))
            .map(Some);
    }
    let start = parse_rfc3339(start_at, observe_schedule_failure)
        .ok_or(CaptureScheduleError::TimestampInvalid)?;
    if let Some(end_time_text) = end_time_text.filter(|value| has_text(value)) {
        let context = Context::new(start.with_timezone(&Utc), zone).with_settings(settings.clone());
        let end_time = accepted_moment(resolve_phrase(
            end_time_text.trim(),
            Role::EventStart,
            CaptureKind::CalendarEvent,
            &context,
        ))?
        .time
        .ok_or(CaptureScheduleError::TextNotUnderstood)?;
        let start_date = start.with_timezone(&zone).date_naive();
        let mut end = wall_clock_instant(
            zone,
            start_date.and_time(end_time),
            observe_schedule_failure,
        )?;
        if end <= start {
            let next_date = start_date
                .succ_opt()
                .ok_or(CaptureScheduleError::TimestampInvalid)?;
            end = wall_clock_instant(zone, next_date.and_time(end_time), observe_schedule_failure)?;
        }
        return format_utc(end, observe_schedule_failure).map(Some);
    }
    let minutes = duration_minutes.unwrap_or(settings.default_event_minutes);
    start
        .checked_add_signed(Duration::minutes(i64::from(minutes)))
        .ok_or(CaptureScheduleError::TimestampInvalid)
        .and_then(|value| format_utc(value, observe_schedule_failure))
        .map(Some)
}

pub fn keep_picked_time(
    due: &mut Option<CaptureTaskDue>,
    schedule: &mut Option<CaptureEventSchedule>,
    reminder: &mut Option<String>,
    reminder_day: Option<&str>,
    picked_at: &str,
    picked_end_at: Option<&str>,
    timezone: &str,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<(), CaptureScheduleError> {
    let zone = parse_timezone(timezone)?;
    let picked = parse_rfc3339(picked_at, observe_schedule_failure)
        .ok_or(CaptureScheduleError::TimestampInvalid)?;
    let at_picked_time = |day: &str| {
        let day = parse_date(day, observe_schedule_failure)?;
        wall_clock_instant(
            zone,
            day.and_time(picked.with_timezone(&zone).time()),
            observe_schedule_failure,
        )
    };
    if let Some(CaptureTaskDue::Date(day)) = due {
        *due = Some(CaptureTaskDue::At(format_utc(
            at_picked_time(day)?,
            observe_schedule_failure,
        )?));
    }
    if let Some(day) = reminder_day {
        *reminder = Some(format_utc(at_picked_time(day)?, observe_schedule_failure)?);
    }
    if let Some(CaptureEventSchedule::Date { start_date, .. }) = schedule {
        let start = at_picked_time(start_date)?;
        let end_at = picked_end_at
            .map(|end| {
                parse_rfc3339(end, observe_schedule_failure)
                    .and_then(|end| end.checked_add_signed(start - picked))
                    .ok_or(CaptureScheduleError::TimestampInvalid)
                    .and_then(|end| format_utc(end, observe_schedule_failure))
            })
            .transpose()?;
        *schedule = Some(CaptureEventSchedule::At {
            start_at: format_utc(start, observe_schedule_failure)?,
            end_at,
        });
    }
    Ok(())
}

pub fn end_after_start_moves(
    start_at: &str,
    end_at: &str,
    moved_start_at: &str,
    timezone: &str,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<String, CaptureScheduleError> {
    let zone = parse_timezone(timezone)?;
    let local = |at: &str| {
        parse_rfc3339(at, observe_schedule_failure)
            .map(|at| at.with_timezone(&zone).naive_local())
            .ok_or(CaptureScheduleError::TimestampInvalid)
    };
    let end = local(end_at)?
        .checked_add_signed(local(moved_start_at)? - local(start_at)?)
        .ok_or(CaptureScheduleError::TimestampInvalid)?;
    format_utc(
        wall_clock_instant(zone, end, observe_schedule_failure)?,
        observe_schedule_failure,
    )
}

pub fn preview_moment_utc_instant(
    moment: &PreviewMoment,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Option<String> {
    moment
        .instant
        .as_deref()
        .and_then(|value| parse_rfc3339(value, observe_schedule_failure))
        .and_then(|instant| {
            format_utc(instant, observe_schedule_failure).map_or_else(
                |diagnostic_discard_error| {
                    drop(diagnostic_discard_error);
                    None
                },
                Some,
            )
        })
}

pub fn preview_event_schedule(
    schedule: Option<&PreviewSchedule>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Option<CaptureEventSchedule> {
    let schedule = schedule?;
    let start = schedule.start.as_ref()?;
    if let Some(start_at) = preview_moment_utc_instant(start, observe_schedule_failure) {
        return Some(CaptureEventSchedule::At {
            start_at,
            end_at: schedule
                .end
                .as_ref()
                .and_then(|value| preview_moment_utc_instant(value, observe_schedule_failure)),
        });
    }
    if !start.all_day {
        return None;
    }
    let end = schedule
        .end
        .as_ref()
        .filter(|end| end.all_day)
        .and_then(|end| {
            parse_date(&end.date, observe_schedule_failure).map_or_else(
                |diagnostic_discard_error| {
                    drop(diagnostic_discard_error);
                    None
                },
                Some,
            )
        });
    all_day_event(
        parse_date(&start.date, observe_schedule_failure).map_or_else(
            |diagnostic_discard_error| {
                drop(diagnostic_discard_error);
                None
            },
            Some,
        )?,
        end,
        observe_schedule_failure,
    )
    .map_or_else(
        |diagnostic_discard_error| {
            drop(diagnostic_discard_error);
            None
        },
        Some,
    )
}

pub fn preview_task_due(
    schedule: Option<&PreviewSchedule>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Option<CaptureTaskDue> {
    let start = schedule?.start.as_ref()?;
    match preview_moment_utc_instant(start, observe_schedule_failure) {
        Some(instant) => Some(CaptureTaskDue::At(instant)),
        None if start.all_day => NaiveDate::parse_from_str(&start.date, "%Y-%m-%d")
            .map_or_else(
                |diagnostic_discard_error| {
                    observe_schedule_failure(CaptureScheduleError::PreviewTaskDate(
                        diagnostic_discard_error.kind().into(),
                    ));
                    None
                },
                Some,
            )
            .and_then(|date| {
                format_date(date, observe_schedule_failure).map_or_else(
                    |diagnostic_discard_error| {
                        drop(diagnostic_discard_error);
                        None
                    },
                    Some,
                )
            })
            .map(CaptureTaskDue::Date),
        None => None,
    }
}

pub fn preview_reminder_trigger_utc_instant(
    schedule: &PreviewSchedule,
    timezone: &str,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Option<String> {
    let Some(notify_at) = schedule.notify_at.as_deref() else {
        return schedule
            .start
            .as_ref()
            .and_then(|value| preview_moment_utc_instant(value, observe_schedule_failure));
    };
    let zone = parse_timezone(timezone).map_or_else(
        |diagnostic_discard_error| {
            observe_schedule_failure(CaptureScheduleError::TimezoneUnknown);
            drop(diagnostic_discard_error);
            None
        },
        Some,
    )?;
    let local = NaiveDateTime::parse_from_str(notify_at, "%Y-%m-%dT%H:%M:%S").map_or_else(
        |diagnostic_discard_error| {
            observe_schedule_failure(CaptureScheduleError::PreviewReminderLocal(
                diagnostic_discard_error.kind().into(),
            ));
            None
        },
        Some,
    )?;
    wall_clock_instant(zone, local, observe_schedule_failure)
        .and_then(|value| format_utc(value, observe_schedule_failure))
        .map_or_else(
            |diagnostic_discard_error| {
                drop(diagnostic_discard_error);
                None
            },
            Some,
        )
}

pub fn capture_timezone_is_known(timezone: &str) -> bool {
    parse_timezone(timezone).is_ok()
}

fn accepted_moment(resolution: LineResolution) -> Result<Moment, CaptureScheduleError> {
    let moment = resolution
        .start
        .ok_or(CaptureScheduleError::TextNotUnderstood)?;
    let refused = |warnings: &[Warning]| {
        warnings
            .iter()
            .any(|warning| REFUSED_SCHEDULE_WARNINGS.contains(&warning.code))
    };
    if refused(&resolution.warnings) || refused(&moment.warnings) {
        return Err(CaptureScheduleError::TextNotUnderstood);
    }
    Ok(moment)
}

fn all_day_notification_instant(
    moment: &Moment,
    notify_at: Option<NaiveDateTime>,
    context: &Context,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<DateTime<FixedOffset>, CaptureScheduleError> {
    let local = notify_at.unwrap_or_else(|| {
        moment
            .date
            .and_time(context.settings.default_notification_time)
    });
    wall_clock_instant(context.zone, local, observe_schedule_failure)
}

fn wall_clock_instant(
    zone: Tz,
    local: NaiveDateTime,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<DateTime<FixedOffset>, CaptureScheduleError> {
    match to_instant(zone, local) {
        (_, Some(warning)) if warning.code == WarningCode::DstGapShifted => {
            observe_schedule_failure(CaptureScheduleError::WallClockDstGap);
            Err(CaptureScheduleError::TextNotUnderstood)
        }
        (instant, _) => Ok(instant),
    }
}

fn has_text(value: &str) -> bool {
    !value.trim().is_empty()
}

fn now_from_request(
    now_iso: Option<&str>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<DateTime<Utc>, CaptureScheduleError> {
    match now_iso {
        Some(value) => parse_rfc3339(value, observe_schedule_failure)
            .map(|now| now.with_timezone(&Utc))
            .ok_or(CaptureScheduleError::TimestampInvalid),
        None => Ok(DateTime::<Utc>::from(facets_clock_entropy::wall_now())),
    }
}

fn parse_timezone(value: &str) -> Result<Tz, CaptureScheduleError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("utc") {
        return Ok(Tz::UTC);
    }
    trimmed
        .parse::<Tz>()
        .map_err(|kalandar_dates::chrono_tz::ParseError { .. }| {
            CaptureScheduleError::TimestampInvalid
        })
}

fn parse_rfc3339(
    value: &str,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(value).map_or_else(
        |diagnostic_discard_error| {
            observe_schedule_failure(CaptureScheduleError::Rfc3339Probe(
                diagnostic_discard_error.kind().into(),
            ));
            None
        },
        Some,
    )
}

fn format_utc(
    value: DateTime<FixedOffset>,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<String, CaptureScheduleError> {
    let utc = value.with_timezone(&Utc);
    if !(0..=9999).contains(&utc.year()) {
        observe_schedule_failure(CaptureScheduleError::UtcYearOutOfRange);
        return Err(CaptureScheduleError::TimestampInvalid);
    }
    Ok(utc.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn format_date(
    value: NaiveDate,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<String, CaptureScheduleError> {
    if !(0..=9999).contains(&value.year()) {
        observe_schedule_failure(CaptureScheduleError::DateYearOutOfRange);
        return Err(CaptureScheduleError::TimestampInvalid);
    }
    Ok(value.format("%Y-%m-%d").to_string())
}

impl From<chrono::format::ParseErrorKind> for DateParseFailure {
    fn from(kind: chrono::format::ParseErrorKind) -> Self {
        match kind {
            chrono::format::ParseErrorKind::OutOfRange => Self::OutOfRange,
            chrono::format::ParseErrorKind::Impossible => Self::Impossible,
            chrono::format::ParseErrorKind::NotEnough => Self::NotEnough,
            chrono::format::ParseErrorKind::Invalid => Self::Invalid,
            chrono::format::ParseErrorKind::TooShort => Self::TooShort,
            chrono::format::ParseErrorKind::TooLong => Self::TooLong,
            chrono::format::ParseErrorKind::BadFormat => Self::BadFormat,
            _ => Self::Other,
        }
    }
}
