use chrono::{DateTime, SecondsFormat, Utc};
use facets_store::{
    StoreError, StoredBackgroundNotificationRecord, StoredBackgroundReminderIntent,
    StoredReminderScheduleRegistration,
};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};

pub(super) fn instant(value: &str) -> Result<DateTime<Utc>, StoreError> {
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.with_timezone(&Utc))
        .map_err(|_| {
            StoreError::Validation(facets_store::StoreValidationFailure::ReminderTimestampParse)
        })
}

#[derive(serde::Deserialize, serde::Serialize)]
struct CapturedReminderRecurrence {
    rrule: String,
    timezone: String,
    #[serde(default)]
    exdates: Vec<String>,
}

pub(super) struct ExecutableReminderSchedule {
    start: DateTime<Utc>,
    recurrence: Option<RRuleSet>,
    normalized_json: Option<String>,
}

impl ExecutableReminderSchedule {
    pub(super) fn from_capture(start: &str, recurrence: Option<&str>) -> Result<Self, StoreError> {
        use chrono::TimeZone;
        let start = instant(start)?;
        let Some(recurrence) = recurrence else {
            return Ok(Self {
                start,
                recurrence: None,
                normalized_json: None,
            });
        };
        let mut captured: CapturedReminderRecurrence =
            serde_json::from_str(recurrence).map_err(|_| {
                StoreError::Serialization(
                    facets_store::StoreSerializationFailure::ReminderRecurrenceDecode,
                )
            })?;
        let timezone = captured
            .timezone
            .parse::<chrono_tz::Tz>()
            .map(Tz::Tz)
            .map_err(|_| {
                StoreError::Validation(facets_store::StoreValidationFailure::ReminderTimezoneParse)
            })?;
        let local_start = start.with_timezone(&timezone);
        let mut parts = Vec::new();
        for part in captured.rrule.split(';') {
            if let Some(until) = part.strip_prefix("UNTIL=").filter(|value| value.len() == 8) {
                let day = chrono::NaiveDate::parse_from_str(until, "%Y%m%d").map_err(|_| {
                    StoreError::Validation(
                        facets_store::StoreValidationFailure::ReminderUntilDateParse,
                    )
                })?;
                let end = day.and_hms_opt(23, 59, 59).ok_or({
                    StoreError::Validation(
                        facets_store::StoreValidationFailure::ReminderUntilTimeInvalid,
                    )
                })?;
                let end = timezone.from_local_datetime(&end).latest().ok_or({
                    StoreError::Validation(
                        facets_store::StoreValidationFailure::ReminderUntilTimezoneInvalid,
                    )
                })?;
                parts.push(format!(
                    "UNTIL={}",
                    end.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ")
                ));
            } else {
                parts.push(part.to_owned());
            }
        }
        captured.rrule = parts.join(";");
        let rule = captured
            .rrule
            .parse::<RRule<Unvalidated>>()
            .map_err(|_| {
                StoreError::Validation(facets_store::StoreValidationFailure::ReminderRuleParse)
            })?
            .validate(local_start)
            .map_err(|_| {
                StoreError::Validation(facets_store::StoreValidationFailure::ReminderRuleValidate)
            })?;
        let mut set = RRuleSet::new(local_start).rrule(rule);
        for exception in &mut captured.exdates {
            let date = if let Ok(date) = instant(exception) {
                date.with_timezone(&timezone)
            } else {
                let local = chrono::NaiveDateTime::parse_from_str(exception, "%Y-%m-%dT%H:%M:%S")
                    .or_else(|_| {
                        chrono::NaiveDate::parse_from_str(exception, "%Y-%m-%d")
                            .map(|date| date.and_time(local_start.time()))
                    })
                    .map_err(|_| {
                        StoreError::Validation(
                            facets_store::StoreValidationFailure::ReminderExceptionDateParse,
                        )
                    })?;
                timezone.from_local_datetime(&local).earliest().ok_or({
                    StoreError::Validation(
                        facets_store::StoreValidationFailure::ReminderExceptionTimezoneInvalid,
                    )
                })?
            };
            *exception = date
                .with_timezone(&Utc)
                .to_rfc3339_opts(SecondsFormat::Millis, true);
            set = set.exdate(date);
        }
        let normalized_json = Some(serde_json::to_string(&captured).map_err(|_| {
            StoreError::Serialization(
                facets_store::StoreSerializationFailure::ReminderRecurrenceEncode,
            )
        })?);
        Ok(Self {
            start,
            recurrence: Some(set),
            normalized_json,
        })
    }

    pub(super) fn normalized_json(self) -> Option<String> {
        self.normalized_json
    }

    fn between(self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<DateTime<Utc>> {
        let Some(set) = self.recurrence else {
            return (self.start >= from && self.start < to)
                .then_some(self.start)
                .into_iter()
                .collect();
        };
        let timezone = set.get_dt_start().timezone();
        set.after(from.with_timezone(&timezone))
            .before((to - chrono::Duration::nanoseconds(1)).with_timezone(&timezone))
            .all(WINDOW_OCCURRENCE_LIMIT)
            .dates
            .iter()
            .map(|date| date.with_timezone(&Utc))
            .collect()
    }

    fn next(self, cutoff: Option<DateTime<Utc>>) -> Result<Option<String>, StoreError> {
        Ok(self.occurrences(cutoff, 1)?.into_iter().next())
    }

    fn next_counted(
        self,
        after: DateTime<Utc>,
    ) -> Result<Option<(DateTime<Utc>, u32)>, StoreError> {
        let counted = self.recurrence.clone().filter(|set| {
            set.get_rrule()
                .iter()
                .any(|rule| rule.get_count().is_some())
        });
        let Some(next) = self.next(Some(after))? else {
            return Ok(None);
        };
        let next = instant(&next)?;
        let passed = counted.map_or(1, |set| {
            let timezone = set.get_dt_start().timezone();
            set.set_exdates(Vec::new())
                .before((next - chrono::Duration::nanoseconds(1)).with_timezone(&timezone))
                .all(u16::MAX)
                .dates
                .len()
        });
        Ok(Some((next, u32::try_from(passed).unwrap_or(u32::MAX))))
    }

    fn occurrences(
        self,
        cutoff: Option<DateTime<Utc>>,
        limit: u16,
    ) -> Result<Vec<String>, StoreError> {
        let Some(set) = self.recurrence else {
            return Ok(cutoff
                .is_none_or(|cutoff| self.start > cutoff)
                .then(|| self.start.to_rfc3339_opts(SecondsFormat::Millis, true))
                .into_iter()
                .collect());
        };
        let timezone = set.get_dt_start().timezone();
        let after = cutoff.map_or(self.start, |cutoff| {
            cutoff + chrono::Duration::nanoseconds(1)
        });
        let result = set.after(after.with_timezone(&timezone)).all(limit);
        if result.dates.is_empty() && result.limited {
            return Err(StoreError::Validation(
                facets_store::StoreValidationFailure::ReminderExpansionLimit,
            ));
        }
        Ok(result
            .dates
            .iter()
            .map(|date| {
                date.with_timezone(&Utc)
                    .to_rfc3339_opts(SecondsFormat::Millis, true)
            })
            .collect())
    }
}

pub(super) struct ReminderOccurrenceSnapshot {
    latest: std::collections::BTreeMap<
        (facets_sync::SpaceId, String, String),
        (bool, String, StoredBackgroundNotificationRecord),
    >,
    consumed: std::collections::BTreeMap<(facets_sync::SpaceId, String, String), DateTime<Utc>>,
    scheduled:
        std::collections::BTreeMap<(facets_sync::SpaceId, String, String), (DateTime<Utc>, String)>,
}

impl ReminderOccurrenceSnapshot {
    pub(super) fn from_reminder_history(
        registrations: &[StoredReminderScheduleRegistration],
        notifications: Vec<StoredBackgroundNotificationRecord>,
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
    ) -> Result<Self, StoreError> {
        let notifications = notifications
            .into_iter()
            .map(|notification| (notification.notification_id.clone(), notification))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut snapshot = Self {
            latest: Default::default(),
            consumed: Default::default(),
            scheduled: Default::default(),
        };
        for registration in registrations {
            let Some(notification) = notifications.get(&registration.notification_id) else {
                continue;
            };
            let key = (
                registration.space_id.clone(),
                registration.reminder_id.clone(),
                registration.schedule_generation.clone(),
            );
            if registration.registration_state
                == facets_store::ReminderScheduleRegistrationState::Scheduled
                && notification.notification_state
                    == facets_store::BackgroundNotificationState::Pending
            {
                let date = instant(&registration.remind_at)?;
                let entry = (date, registration.remind_at.clone());
                snapshot
                    .scheduled
                    .entry(key.clone())
                    .and_modify(|current| {
                        if date < current.0 {
                            *current = entry.clone();
                        }
                    })
                    .or_insert(entry);
            }
            let delivered = notification
                .delivered_at
                .as_ref()
                .or(notification.dismissed_at.as_ref())
                .or(notification.clicked_at.as_ref());
            let rank = (delivered.is_some(), &registration.remind_at);
            if snapshot
                .latest
                .get(&key)
                .is_none_or(|(consumed, remind_at, _)| rank > (*consumed, remind_at))
            {
                snapshot
                    .latest
                    .insert(key.clone(), (rank.0, rank.1.clone(), notification.clone()));
            }
            if let Some(delivered) = delivered {
                let delivered = match delivered.parse::<i64>() {
                    Ok(milliseconds) => {
                        DateTime::from_timestamp_millis(milliseconds)
                            .ok_or(StoreError::Validation(
                            facets_store::StoreValidationFailure::ReminderDeliveryTimestampInvalid,
                        ))?
                    }
                    Err(diagnostic_discard_error) => {
                        let diagnostic_discard_cause = crate::RuntimeDiagnosticErrorClass::background_delivery_millis_diagnostic_class(diagnostic_discard_error.kind());
                        diagnostics.record_runtime_local_failure(
                            diagnostic_discard_cause.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_cause,
                            false,
                        );
                        instant(delivered)?
                    }
                };
                let consumed = instant(&registration.remind_at)?.max(delivered);
                snapshot
                    .consumed
                    .entry(key)
                    .and_modify(|previous| *previous = (*previous).max(consumed))
                    .or_insert(consumed);
            }
        }
        Ok(snapshot)
    }

    pub(super) fn next_scheduled(&self, intent: &StoredBackgroundReminderIntent) -> Option<String> {
        let key = (
            intent.space_id.clone(),
            intent.reminder_id.clone(),
            intent.schedule_generation.clone(),
        );
        let (date, remind_at) = self.scheduled.get(&key)?;
        if self
            .consumed
            .get(&key)
            .is_some_and(|consumed| date <= consumed)
        {
            return None;
        }
        Some(remind_at.clone())
    }

    pub(super) fn latest(
        &self,
        intent: &StoredBackgroundReminderIntent,
    ) -> Option<&StoredBackgroundNotificationRecord> {
        self.latest
            .get(&(
                intent.space_id.clone(),
                intent.reminder_id.clone(),
                intent.schedule_generation.clone(),
            ))
            .map(|(_, _, notification)| notification)
    }
}

fn consumed_until(
    intent: &StoredBackgroundReminderIntent,
    snapshot: &ReminderOccurrenceSnapshot,
) -> Option<DateTime<Utc>> {
    snapshot
        .consumed
        .get(&(
            intent.space_id.clone(),
            intent.reminder_id.clone(),
            intent.schedule_generation.clone(),
        ))
        .copied()
}

pub(super) fn now() -> Option<DateTime<Utc>> {
    facets_clock_entropy::positive_unix_time_ms()
        .map(|now| DateTime::from(std::time::UNIX_EPOCH + std::time::Duration::from_millis(now)))
}

pub(super) fn next_occurrence(
    intent: &StoredBackgroundReminderIntent,
    snapshot: &ReminderOccurrenceSnapshot,
    now: Option<DateTime<Utc>>,
) -> Result<Option<String>, StoreError> {
    let not_before = now.filter(|_| {
        !crate::AlertKind::of(&intent.reminder_id)
            .0
            .alerts_when_missed()
    });
    ExecutableReminderSchedule::from_capture(&intent.remind_at, intent.recurrence_json.as_deref())?
        .next(consumed_until(intent, snapshot).max(not_before))
}

const WINDOW_OCCURRENCE_LIMIT: u16 = 500;

pub(super) fn occurrences_between(
    start: &str,
    recurrence: Option<&str>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<Vec<DateTime<Utc>>, StoreError> {
    Ok(ExecutableReminderSchedule::from_capture(start, recurrence)?.between(from, to))
}

pub(super) fn schedule_date(text: &str) -> Result<chrono::NaiveDate, StoreError> {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| {
        StoreError::Validation(facets_store::StoreValidationFailure::OperationalScheduleDateParse)
    })
}

fn noon(timezone: Tz, day: chrono::NaiveDate) -> Result<DateTime<Utc>, StoreError> {
    use chrono::TimeZone;
    timezone
        .from_local_datetime(&day.and_time(chrono::NaiveTime::MIN + chrono::Duration::hours(12)))
        .earliest()
        .map(|noon| noon.with_timezone(&Utc))
        .ok_or(StoreError::Validation(
            facets_store::StoreValidationFailure::ReminderTimestampParse,
        ))
}

fn local_date(at: DateTime<Utc>, timezone: Tz) -> chrono::NaiveDate {
    at.with_timezone(&timezone).date_naive()
}

fn noon_schedule(
    start: chrono::NaiveDate,
    recurrence: &str,
) -> Result<(ExecutableReminderSchedule, Tz), StoreError> {
    let at = |instant: DateTime<Utc>| instant.to_rfc3339_opts(SecondsFormat::Millis, true);
    let timezone =
        ExecutableReminderSchedule::from_capture(&at(noon(Tz::UTC, start)?), Some(recurrence))?
            .recurrence
            .map(|set| set.get_dt_start().timezone())
            .ok_or(StoreError::Validation(
                facets_store::StoreValidationFailure::ReminderTimezoneParse,
            ))?;
    Ok((
        ExecutableReminderSchedule::from_capture(&at(noon(timezone, start)?), Some(recurrence))?,
        timezone,
    ))
}

pub(super) fn dates_between(
    start: chrono::NaiveDate,
    recurrence: &str,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Result<Vec<chrono::NaiveDate>, StoreError> {
    let (schedule, timezone) = noon_schedule(start, recurrence)?;
    let window = chrono::Duration::hours(6);
    Ok(schedule
        .between(noon(timezone, from)? - window, noon(timezone, to)? + window)
        .into_iter()
        .map(|date| local_date(date, timezone))
        .filter(|date| (from..=to).contains(date))
        .collect())
}

pub(super) fn next_task_due(
    due: &str,
    recurrence: &str,
    after: &str,
) -> Result<Option<(String, u32)>, StoreError> {
    let (schedule, after, zone) = if due.len() == 10 {
        let (schedule, timezone) = noon_schedule(schedule_date(due)?, recurrence)?;
        let day = schedule_date(due)?.max(schedule_date(after)?);
        (schedule, noon(timezone, day)?, Some(timezone))
    } else {
        let schedule = ExecutableReminderSchedule::from_capture(due, Some(recurrence))?;
        (schedule, instant(due)?.max(instant(after)?), None)
    };
    Ok(schedule.next_counted(after)?.map(|(next, passed)| {
        let next = match zone {
            Some(timezone) => local_date(next, timezone).format("%Y-%m-%d").to_string(),
            None => next.to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        (next, passed)
    }))
}

pub(super) fn upcoming_occurrences(
    intent: &StoredBackgroundReminderIntent,
    snapshot: &ReminderOccurrenceSnapshot,
    now: DateTime<Utc>,
    limit: u16,
) -> Result<Vec<String>, StoreError> {
    let consumed = consumed_until(intent, snapshot);
    ExecutableReminderSchedule::from_capture(&intent.remind_at, intent.recurrence_json.as_deref())?
        .occurrences(
            Some(consumed.map_or(now, |consumed| consumed.max(now))),
            limit,
        )
}
