use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{
    from_i64, to_i64, validate_loaded_trust_pin_alarm_event, validate_loaded_trust_pin_entry,
    validate_new_trust_pin, NewTrustPin, StoreError, StoredTrustPinAlarmEvent, StoredTrustPinEntry,
    TrustDependentOperationsRefusal, TrustPinAlarmKind, TrustPinEventKind, TrustPinProvenance,
    TrustPinSource, TrustPinStatus, TrustPinStoreError, TrustPinWriteOutcome,
};

pub(crate) fn introduce_or_confirm_trust_pin_to_connection(
    connection: &mut Connection,
    pin: NewTrustPin,
) -> Result<TrustPinWriteOutcome, TrustPinStoreError> {
    validate_new_trust_pin(&pin)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    let outcome = introduce_or_confirm_trust_pin_in_connection(&transaction, pin)?;
    transaction.commit().map_err(StoreError::from)?;
    Ok(outcome)
}

pub(crate) fn reapprove_quarantined_trust_pin_to_connection(
    connection: &mut Connection,
    pin: NewTrustPin,
) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
    validate_new_trust_pin(&pin)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    let entry = reapprove_quarantined_trust_pin_in_connection(&transaction, pin)?;
    transaction.commit().map_err(StoreError::from)?;
    Ok(entry)
}

pub(crate) fn record_manual_verification_trust_pin_to_connection(
    connection: &mut Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
    entry_id: String,
    expected_active_entry_id: &str,
    expected_account_binding_public_key: &[u8],
    provenance: TrustPinProvenance,
) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
    validate_manual_verification_update_inputs(
        owner_account_subject,
        subject_account_id,
        &entry_id,
        expected_active_entry_id,
        expected_account_binding_public_key,
        &provenance,
    )?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    ensure_trust_dependent_operations_allowed_in_connection(
        &transaction,
        owner_account_subject,
        subject_account_id,
    )
    .map_err(|refusal| match refusal {
        TrustDependentOperationsRefusal::PinQuarantined => TrustPinStoreError::ActivePinRequired,
        TrustDependentOperationsRefusal::PinHistoryUnreadable(error) => {
            TrustPinStoreError::Store(error)
        }
    })?;
    let active = load_active_trust_pin_from_connection(
        &transaction,
        owner_account_subject,
        subject_account_id,
    )?
    .ok_or(TrustPinStoreError::ActivePinRequired)?;
    if active.entry_id != expected_active_entry_id
        || active.account_binding_public_key != expected_account_binding_public_key
    {
        return Err(TrustPinStoreError::ManualVerificationStalePin);
    }
    if active.trust_source == TrustPinSource::ManuallyVerified {
        transaction.commit().map_err(StoreError::from)?;
        return Ok(active);
    }
    let mut pin = new_pin_from_active_entry(active.clone(), entry_id, provenance);
    pin.trust_source = TrustPinSource::ManuallyVerified;
    let entry = append_trust_pin_entry(
        &transaction,
        pin,
        TrustPinStatus::Active,
        TrustPinEventKind::Confirmed,
        Some(active.entry_id),
        None,
    )?;
    owe_trust_decisions(&transaction)?;
    transaction.commit().map_err(StoreError::from)?;
    Ok(entry)
}

pub(crate) fn introduce_or_confirm_trust_pin_in_connection(
    connection: &Connection,
    pin: NewTrustPin,
) -> Result<TrustPinWriteOutcome, TrustPinStoreError> {
    ensure_trust_dependent_operations_allowed_in_connection(
        connection,
        &pin.owner_account_subject,
        &pin.subject_account_id,
    )
    .map_err(|refusal| match refusal {
        TrustDependentOperationsRefusal::PinQuarantined => TrustPinStoreError::ActivePinRequired,
        TrustDependentOperationsRefusal::PinHistoryUnreadable(error) => {
            TrustPinStoreError::Store(error)
        }
    })?;
    let active = load_active_trust_pin_from_connection(
        connection,
        &pin.owner_account_subject,
        &pin.subject_account_id,
    )?;
    let Some(active) = active else {
        let entry = append_trust_pin_entry(
            connection,
            pin,
            TrustPinStatus::Active,
            TrustPinEventKind::Introduced,
            None,
            None,
        )?;
        write_held_trust_decision_through(connection, &entry)?;
        return Ok(TrustPinWriteOutcome::Introduced(entry));
    };

    if active.account_binding_public_key != pin.account_binding_public_key {
        let quarantine = append_trust_pin_entry(
            connection,
            pin,
            TrustPinStatus::Quarantined,
            TrustPinEventKind::ConflictQuarantined,
            None,
            Some(active.entry_id.clone()),
        )?;
        let alarm = append_trust_pin_alarm_event(connection, &active, &quarantine)?;
        owe_trust_decisions(connection)?;
        return Ok(TrustPinWriteOutcome::ConflictQuarantined {
            active_entry: active,
            quarantine_entry: quarantine,
            alarm_event: alarm,
        });
    }

    if pin.authority_generation < active.last_accepted_authority_generation {
        return Err(TrustPinStoreError::StaleGeneration {
            accepted_generation: active.last_accepted_authority_generation,
            presented_generation: pin.authority_generation,
        });
    }

    if pin.authority_generation == active.last_accepted_authority_generation {
        if active.subject_clerk_subject_id != pin.subject_clerk_subject_id {
            return Err(StoreError::InvalidTrustPinState.into());
        }
        return Ok(TrustPinWriteOutcome::Confirmed(active));
    }

    let mut pin = pin;
    if active.trust_source == TrustPinSource::ManuallyVerified {
        pin.trust_source = TrustPinSource::ManuallyVerified;
    }
    let entry = append_trust_pin_entry(
        connection,
        pin,
        TrustPinStatus::Active,
        TrustPinEventKind::RecoveryObserved,
        Some(active.entry_id),
        None,
    )?;
    write_held_trust_decision_through(connection, &entry)?;
    crate::spaces::member_profiles::mark_member_profile_due_in_connection(
        connection,
        &entry.subject_account_id,
    )?;
    Ok(TrustPinWriteOutcome::RecoveryObserved(entry))
}

pub(crate) fn apply_trust_decisions_to_connection(
    connection: &mut Connection,
    owner_account_subject: &str,
    contents: &crate::TrustDecisionsContents,
) -> Result<(), TrustPinStoreError> {
    let encoded = serde_json::to_string(contents).map_err(|_| StoreError::InvalidTrustPinState)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    crate::account_record_contents_sql::save_account_record_contents_in_connection(
        &transaction,
        facets_crypto::AccountSealedRecordKind::TrustDecisions,
        &encoded,
        false,
    )?;
    for decision in &contents.decisions {
        if let Some(active) = load_active_trust_pin_from_connection(
            &transaction,
            owner_account_subject,
            &decision.account_id,
        )? {
            write_trust_decision_through(&transaction, &active, decision)?;
        }
    }
    transaction.commit().map_err(StoreError::from)?;
    Ok(())
}

fn write_held_trust_decision_through(
    connection: &Connection,
    active: &StoredTrustPinEntry,
) -> Result<(), TrustPinStoreError> {
    let held = crate::trust::trust_decisions::held_trust_decisions_in_connection(connection)?;
    match held.decision(&active.subject_account_id) {
        Some(decision) => write_trust_decision_through(connection, active, decision),
        None => Ok(()),
    }
}

fn write_trust_decision_through(
    connection: &Connection,
    active: &StoredTrustPinEntry,
    decision: &crate::TrustDecision,
) -> Result<(), TrustPinStoreError> {
    let history = load_trust_pin_history_from_connection(
        connection,
        &active.owner_account_subject,
        &active.subject_account_id,
    )?;
    let already_settled = |key: &[u8]| {
        history.iter().any(|entry| {
            entry.account_binding_public_key == key
                && (entry.status == TrustPinStatus::Quarantined
                    || entry.event_kind == TrustPinEventKind::Reapproved)
        })
    };
    let timestamp_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::TrustTrustPinSqlWriteTrustDecisionThroughCheckClock,
            prior_cause: None,
        })?;
    let sibling_quarantine = decision
        .quarantined_keys
        .iter()
        .filter_map(|key| crate::trust::trust_decisions::key_from_hex(key))
        .find(|key| !already_settled(key));
    if let Some(key) = sibling_quarantine {
        let mut pin = new_pin_from_active_entry(
            active.clone(),
            format!(
                "trust-decision-quarantine-{}-{}",
                active.entry_id,
                crate::trust::trust_decisions::key_hex(&key)
            ),
            TrustPinProvenance {
                timestamp_unix_ms,
                originating_flow: "trust-decisions".to_string(),
                evidence_artifact: key.clone(),
            },
        );
        pin.account_binding_public_key = key;
        let quarantine = append_trust_pin_entry(
            connection,
            pin,
            TrustPinStatus::Quarantined,
            TrustPinEventKind::ConflictQuarantined,
            None,
            Some(active.entry_id.clone()),
        )?;
        append_trust_pin_alarm_event(connection, active, &quarantine)?;
        return Ok(());
    }
    let quarantined_here = matches!(
        latest_trust_pin_status(
            connection,
            &active.owner_account_subject,
            &active.subject_account_id,
        )?,
        Some(TrustPinStatus::Quarantined)
    );
    if !quarantined_here
        && decision.verifies(&active.account_binding_public_key)
        && active.trust_source != TrustPinSource::ManuallyVerified
    {
        let mut pin = new_pin_from_active_entry(
            active.clone(),
            format!("trust-decision-verified-{}", active.entry_id),
            TrustPinProvenance {
                timestamp_unix_ms,
                originating_flow: "trust-decisions".to_string(),
                evidence_artifact: active.account_binding_public_key.clone(),
            },
        );
        pin.trust_source = TrustPinSource::ManuallyVerified;
        append_trust_pin_entry(
            connection,
            pin,
            TrustPinStatus::Active,
            TrustPinEventKind::Confirmed,
            Some(active.entry_id.clone()),
            None,
        )?;
    }
    Ok(())
}

fn reapprove_quarantined_trust_pin_in_connection(
    connection: &Connection,
    pin: NewTrustPin,
) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
    let history = load_trust_pin_history_from_connection(
        connection,
        &pin.owner_account_subject,
        &pin.subject_account_id,
    )?;
    let latest_quarantine = history
        .last()
        .filter(|entry| entry.status == TrustPinStatus::Quarantined)
        .cloned()
        .ok_or(TrustPinStoreError::ReapprovalWithoutQuarantine)?;
    if latest_quarantine.account_binding_public_key != pin.account_binding_public_key
        || latest_quarantine.subject_clerk_subject_id != pin.subject_clerk_subject_id
    {
        return Err(TrustPinStoreError::ReapprovalWithoutQuarantine);
    }
    if pin.authority_generation < latest_quarantine.last_accepted_authority_generation {
        return Err(TrustPinStoreError::StaleGeneration {
            accepted_generation: latest_quarantine.last_accepted_authority_generation,
            presented_generation: pin.authority_generation,
        });
    }
    let latest_active = history
        .iter()
        .rev()
        .find(|entry| entry.status == TrustPinStatus::Active)
        .cloned();

    if let Some(active) = latest_active.as_ref() {
        if active.account_binding_public_key == pin.account_binding_public_key
            && pin.authority_generation < active.last_accepted_authority_generation
        {
            return Err(TrustPinStoreError::StaleGeneration {
                accepted_generation: active.last_accepted_authority_generation,
                presented_generation: pin.authority_generation,
            });
        }
    }

    append_trust_pin_entry(
        connection,
        pin,
        TrustPinStatus::Active,
        TrustPinEventKind::Reapproved,
        latest_active.map(|entry| entry.entry_id),
        Some(latest_quarantine.entry_id),
    )
}

pub(crate) fn load_active_trust_pin_from_connection(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<Option<StoredTrustPinEntry>, StoreError> {
    validate_trust_pin_subjects(owner_account_subject, subject_account_id)?;
    let raw = connection
        .query_row(
            r#"
            SELECT entry_id, owner_account_subject, subject_account_id, subject_clerk_subject_id,
                   account_binding_public_key, last_accepted_authority_generation, trust_source,
                   status, event_kind, supersedes_entry_id, conflict_with_entry_id,
                   provenance_timestamp_unix_ms, originating_flow, evidence_artifact,
                   created_at_unix_ms
            FROM trust_pin_entries
            WHERE owner_account_subject = ?1
              AND subject_account_id = ?2
              AND status = 'active'
            ORDER BY append_sequence DESC
            LIMIT 1
            "#,
            params![owner_account_subject, subject_account_id],
            trust_pin_entry_from_row,
        )
        .optional()?;
    raw.map(validate_loaded_trust_pin_entry).transpose()
}

pub(crate) fn load_active_trust_pins_for_owner_from_connection(
    connection: &Connection,
    owner_account_subject: &str,
) -> Result<Vec<StoredTrustPinEntry>, StoreError> {
    validate_trust_pin_owner(owner_account_subject)?;
    let mut statement = connection.prepare(
        r#"
        SELECT entry_id, owner_account_subject, subject_account_id, subject_clerk_subject_id,
               account_binding_public_key, last_accepted_authority_generation, trust_source,
               status, event_kind, supersedes_entry_id, conflict_with_entry_id,
               provenance_timestamp_unix_ms, originating_flow, evidence_artifact,
               created_at_unix_ms
        FROM trust_pin_entries
        WHERE owner_account_subject = ?1
          AND status = 'active'
        ORDER BY append_sequence DESC
        "#,
    )?;
    let rows = statement.query_map(params![owner_account_subject], trust_pin_entry_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(validate_loaded_trust_pin_entry)
        .collect()
}

pub(crate) fn load_trust_pin_history_from_connection(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<Vec<StoredTrustPinEntry>, StoreError> {
    validate_trust_pin_subjects(owner_account_subject, subject_account_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT entry_id, owner_account_subject, subject_account_id, subject_clerk_subject_id,
               account_binding_public_key, last_accepted_authority_generation, trust_source,
               status, event_kind, supersedes_entry_id, conflict_with_entry_id,
               provenance_timestamp_unix_ms, originating_flow, evidence_artifact,
               created_at_unix_ms
        FROM trust_pin_entries
        WHERE owner_account_subject = ?1 AND subject_account_id = ?2
        ORDER BY append_sequence ASC
        "#,
    )?;
    let rows = statement.query_map(
        params![owner_account_subject, subject_account_id],
        trust_pin_entry_from_row,
    )?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(validate_loaded_trust_pin_entry)
        .collect()
}

pub(crate) fn load_trust_pin_alarm_events_from_connection(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<Vec<StoredTrustPinAlarmEvent>, StoreError> {
    validate_trust_pin_subjects(owner_account_subject, subject_account_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT alarm_id, owner_account_subject, subject_account_id, active_entry_id,
               quarantine_entry_id, alarm_kind, created_at_unix_ms
        FROM trust_pin_alarm_events
        WHERE owner_account_subject = ?1 AND subject_account_id = ?2
        ORDER BY created_at_unix_ms ASC, alarm_id ASC
        "#,
    )?;
    let rows = statement.query_map(params![owner_account_subject, subject_account_id], |row| {
        Ok(StoredTrustPinAlarmEvent {
            alarm_id: row.get(0)?,
            owner_account_subject: row.get(1)?,
            subject_account_id: row.get(2)?,
            active_entry_id: row.get(3)?,
            quarantine_entry_id: row.get(4)?,
            alarm_kind: TrustPinAlarmKind::from_str(&row.get::<_, String>(5)?)
                .map_err(rusqlite::Error::from)?,
            created_at_unix_ms: from_i64(
                row.get::<_, i64>(6)?,
                crate::StoreNumericField::TrustTrustPinSqlLoadTrustPinAlarmEventsFromConnectionReadColumn6,
            )
            .map_err(rusqlite::Error::from)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(validate_loaded_trust_pin_alarm_event)
        .collect()
}

pub(crate) fn ensure_trust_dependent_operations_allowed_in_connection(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<(), TrustDependentOperationsRefusal> {
    let latest_status =
        latest_trust_pin_status(connection, owner_account_subject, subject_account_id)
            .map_err(TrustDependentOperationsRefusal::PinHistoryUnreadable)?;
    if matches!(latest_status, Some(TrustPinStatus::Quarantined)) {
        return Err(TrustDependentOperationsRefusal::PinQuarantined);
    }
    Ok(())
}

fn owe_trust_decisions(connection: &Connection) -> Result<(), StoreError> {
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        connection,
        facets_crypto::AccountSealedRecordKind::TrustDecisions,
    )
}

fn latest_trust_pin_status(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<Option<TrustPinStatus>, StoreError> {
    validate_trust_pin_subjects(owner_account_subject, subject_account_id)?;
    let latest_status = connection
        .query_row(
            r#"
            SELECT status
            FROM trust_pin_entries
            WHERE owner_account_subject = ?1 AND subject_account_id = ?2
            ORDER BY append_sequence DESC
            LIMIT 1
            "#,
            params![owner_account_subject, subject_account_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    latest_status
        .as_deref()
        .map(TrustPinStatus::from_str)
        .transpose()
}

fn append_trust_pin_entry(
    connection: &Connection,
    pin: NewTrustPin,
    status: TrustPinStatus,
    event_kind: TrustPinEventKind,
    supersedes_entry_id: Option<String>,
    conflict_with_entry_id: Option<String>,
) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinEntryCheckClock,
        prior_cause: None,
    })?;
    connection
        .execute(
            r#"
        INSERT INTO trust_pin_entries
          (entry_id, owner_account_subject, subject_account_id, subject_clerk_subject_id,
           account_binding_public_key, last_accepted_authority_generation, trust_source, status,
           event_kind, supersedes_entry_id, conflict_with_entry_id, provenance_timestamp_unix_ms,
           originating_flow, evidence_artifact, created_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
        "#,
            params![
                &pin.entry_id,
                &pin.owner_account_subject,
                &pin.subject_account_id,
                &pin.subject_clerk_subject_id,
                &pin.account_binding_public_key,
                to_i64(pin.authority_generation, crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinEntryWritePinAuthorityGeneration)?,
                pin.trust_source.as_str(),
                status.as_str(),
                event_kind.as_str(),
                supersedes_entry_id,
                conflict_with_entry_id,
                to_i64(pin.provenance.timestamp_unix_ms, crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinEntryWritePinProvenanceTimestampUnixMs)?,
                &pin.provenance.originating_flow,
                &pin.provenance.evidence_artifact,
                to_i64(now, crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinEntryWriteNow)?,
            ],
        )
        .map_err(StoreError::from)?;
    load_trust_pin_entry_by_id(connection, &pin.entry_id)?
        .ok_or(StoreError::InvalidTrustPinState.into())
}

fn append_trust_pin_alarm_event(
    connection: &Connection,
    active: &StoredTrustPinEntry,
    quarantine: &StoredTrustPinEntry,
) -> Result<StoredTrustPinAlarmEvent, TrustPinStoreError> {
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinAlarmEventCheckClock,
        prior_cause: None,
    })?;
    let alarm_id = format!("{}::alarm", quarantine.entry_id);
    connection
        .execute(
            r#"
        INSERT INTO trust_pin_alarm_events
          (alarm_id, owner_account_subject, subject_account_id, active_entry_id,
           quarantine_entry_id, alarm_kind, created_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
            params![
                &alarm_id,
                &quarantine.owner_account_subject,
                &quarantine.subject_account_id,
                &active.entry_id,
                &quarantine.entry_id,
                TrustPinAlarmKind::ConflictingBindingKeyQuarantined.as_str(),
                to_i64(
                    now,
                    crate::StoreNumericField::TrustTrustPinSqlAppendTrustPinAlarmEventWriteNow
                )?,
            ],
        )
        .map_err(StoreError::from)?;
    load_trust_pin_alarm_event_by_id(connection, &alarm_id)?
        .ok_or(StoreError::InvalidTrustPinState.into())
}

fn load_trust_pin_entry_by_id(
    connection: &Connection,
    entry_id: &str,
) -> Result<Option<StoredTrustPinEntry>, StoreError> {
    let raw = connection
        .query_row(
            r#"
            SELECT entry_id, owner_account_subject, subject_account_id, subject_clerk_subject_id,
                   account_binding_public_key, last_accepted_authority_generation, trust_source,
                   status, event_kind, supersedes_entry_id, conflict_with_entry_id,
                   provenance_timestamp_unix_ms, originating_flow, evidence_artifact,
                   created_at_unix_ms
            FROM trust_pin_entries
            WHERE entry_id = ?1
            LIMIT 1
            "#,
            params![entry_id],
            trust_pin_entry_from_row,
        )
        .optional()?;
    raw.map(validate_loaded_trust_pin_entry).transpose()
}

fn load_trust_pin_alarm_event_by_id(
    connection: &Connection,
    alarm_id: &str,
) -> Result<Option<StoredTrustPinAlarmEvent>, StoreError> {
    let raw = connection
        .query_row(
            r#"
            SELECT alarm_id, owner_account_subject, subject_account_id, active_entry_id,
                   quarantine_entry_id, alarm_kind, created_at_unix_ms
            FROM trust_pin_alarm_events
            WHERE alarm_id = ?1
            LIMIT 1
            "#,
            params![alarm_id],
            |row| {
                Ok(StoredTrustPinAlarmEvent {
                    alarm_id: row.get(0)?,
                    owner_account_subject: row.get(1)?,
                    subject_account_id: row.get(2)?,
                    active_entry_id: row.get(3)?,
                    quarantine_entry_id: row.get(4)?,
                    alarm_kind: TrustPinAlarmKind::from_str(&row.get::<_, String>(5)?)
                        .map_err(rusqlite::Error::from)?,
                    created_at_unix_ms: from_i64(
                        row.get::<_, i64>(6)?,
                        crate::StoreNumericField::TrustTrustPinSqlLoadTrustPinAlarmEventByIdReadColumn6,
                    )
                    .map_err(rusqlite::Error::from)?,
                })
            },
        )
        .optional()?;
    raw.map(validate_loaded_trust_pin_alarm_event).transpose()
}

fn trust_pin_entry_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredTrustPinEntry> {
    Ok(StoredTrustPinEntry {
        entry_id: row.get(0)?,
        owner_account_subject: row.get(1)?,
        subject_account_id: row.get(2)?,
        subject_clerk_subject_id: row.get(3)?,
        account_binding_public_key: row.get(4)?,
        last_accepted_authority_generation: from_i64(
            row.get::<_, i64>(5)?,
            crate::StoreNumericField::TrustTrustPinSqlTrustPinEntryFromRowReadColumn5,
        )
        .map_err(rusqlite::Error::from)?,
        trust_source: TrustPinSource::from_str(&row.get::<_, String>(6)?)
            .map_err(rusqlite::Error::from)?,
        status: TrustPinStatus::from_str(&row.get::<_, String>(7)?)
            .map_err(rusqlite::Error::from)?,
        event_kind: TrustPinEventKind::from_str(&row.get::<_, String>(8)?)
            .map_err(rusqlite::Error::from)?,
        supersedes_entry_id: row.get(9)?,
        conflict_with_entry_id: row.get(10)?,
        provenance: TrustPinProvenance {
            timestamp_unix_ms: from_i64(
                row.get::<_, i64>(11)?,
                crate::StoreNumericField::TrustTrustPinSqlTrustPinEntryFromRowReadColumn11,
            )
            .map_err(rusqlite::Error::from)?,
            originating_flow: row.get(12)?,
            evidence_artifact: row.get(13)?,
        },
        created_at_unix_ms: from_i64(
            row.get::<_, i64>(14)?,
            crate::StoreNumericField::TrustTrustPinSqlTrustPinEntryFromRowReadColumn14,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn validate_trust_pin_subjects(
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<(), StoreError> {
    validate_trust_pin_owner(owner_account_subject)?;
    if required_text_is_invalid(subject_account_id) {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(())
}

fn validate_trust_pin_owner(owner_account_subject: &str) -> Result<(), StoreError> {
    crate::validation::validate_text(
        crate::StoreValidationField::OwnerAccountSubject,
        owner_account_subject,
    )?;
    if owner_account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    Ok(())
}

fn validate_manual_verification_update_inputs(
    owner_account_subject: &str,
    subject_account_id: &str,
    entry_id: &str,
    expected_active_entry_id: &str,
    expected_account_binding_public_key: &[u8],
    provenance: &TrustPinProvenance,
) -> Result<(), StoreError> {
    validate_trust_pin_subjects(owner_account_subject, subject_account_id)?;
    if required_text_is_invalid(entry_id)
        || required_text_is_invalid(expected_active_entry_id)
        || expected_account_binding_public_key.is_empty()
        || provenance.timestamp_unix_ms == 0
        || required_text_is_invalid(&provenance.originating_flow)
        || provenance.evidence_artifact.is_empty()
    {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(())
}

fn new_pin_from_active_entry(
    active: StoredTrustPinEntry,
    entry_id: String,
    provenance: TrustPinProvenance,
) -> NewTrustPin {
    NewTrustPin {
        entry_id,
        owner_account_subject: active.owner_account_subject,
        subject_account_id: active.subject_account_id,
        subject_clerk_subject_id: active.subject_clerk_subject_id,
        account_binding_public_key: active.account_binding_public_key,
        authority_generation: active.last_accepted_authority_generation,
        trust_source: active.trust_source,
        provenance,
    }
}
