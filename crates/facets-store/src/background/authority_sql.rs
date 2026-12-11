use crate::validation::validate_required;
use crate::{
    from_i64, to_i64, validate_background_notification_record,
    validate_background_reminder_intent_replacement_storage_batch,
    validate_reminder_schedule_registration, BackgroundCleanupMarkerKind,
    BackgroundNotificationState, NewBackgroundCleanupMarker, NewBackgroundNotificationRecord,
    NewBackgroundReminderIntent, NewReminderScheduleRegistration,
    ReminderScheduleRegistrationState, StoreError, StoredBackgroundCleanupMarker,
    StoredBackgroundNotificationRecord, StoredBackgroundReminderIntent,
    StoredReminderScheduleRegistration,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

pub(crate) fn replace_background_reminder_intents_in_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    intents: Vec<NewBackgroundReminderIntent>,
) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError> {
    let transaction = connection.transaction()?;
    replace_scoped_reminder_intents_in_transaction(&transaction, space_id, intents)?;
    transaction.commit()?;
    Ok(
        list_all_background_reminder_intents_from_connection(connection)?
            .into_iter()
            .filter(|intent| intent.space_id == *space_id)
            .collect(),
    )
}

fn replace_scoped_reminder_intents_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    intents: Vec<NewBackgroundReminderIntent>,
) -> Result<(), StoreError> {
    validate_background_reminder_intent_replacement_storage_batch(&intents)?;
    if intents.iter().any(|intent| intent.space_id != *space_id) {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::BackgroundReminderIntentSpaceMismatch,
        ));
    }
    transaction.execute(
        "DELETE FROM background_reminder_intents WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundAuthoritySqlReplaceScopedReminderIntentsInTransactionCheckClock, prior_cause: None })?;
    for intent in intents {
        transaction.execute(
            r#"
            INSERT INTO background_reminder_intents (
              intent_id,
              reminder_id,
              space_id,
              source_project_id,
              title,
              body,
              remind_at,
              recurrence_json,
              schedule_generation,
              intent_generation,
              grant_epoch,
              created_at_unix_ms,
              updated_at_unix_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?13, ?8, ?9, ?10, ?11, ?12)
            "#,
            params![
                &intent.intent_id,
                &intent.reminder_id,
                intent.space_id.as_str(),
                &intent.source_project_id,
                &intent.title,
                &intent.body,
                &intent.remind_at,
                &intent.schedule_generation,
                &intent.intent_generation,
                to_i64(intent.grant_epoch, crate::StoreNumericField::BackgroundAuthoritySqlReplaceScopedReminderIntentsInTransactionWriteIntentGrantEpoch)?,
                to_i64(now_unix_ms, crate::StoreNumericField::BackgroundAuthoritySqlReplaceScopedReminderIntentsInTransactionWriteNowUnixMs)?,
                to_i64(now_unix_ms, crate::StoreNumericField::BackgroundAuthoritySqlReplaceScopedReminderIntentsInTransactionWriteNowUnixMsStep2)?,
                &intent.recurrence_json,
            ],
        )?;
    }
    Ok(())
}

pub(crate) fn current_background_reminder_time_in_connection(
    connection: &Connection,
    notification_id: &str,
) -> Result<Option<(String, bool)>, StoreError> {
    Ok(connection.query_row(
        "SELECT intent.remind_at, intent.recurrence_json IS NOT NULL FROM background_reminder_schedule_registrations AS registration JOIN background_reminder_intents AS intent ON intent.space_id = registration.space_id AND intent.reminder_id = registration.reminder_id AND intent.schedule_generation = registration.schedule_generation AND intent.grant_epoch = registration.grant_epoch WHERE registration.notification_id = ?1 LIMIT 1",
        params![notification_id], |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?)
}

pub(crate) fn list_all_background_reminder_intents_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT
          intent_id,
          reminder_id,
          space_id,
          source_project_id,
          title,
          body,
          remind_at,
          recurrence_json,
          schedule_generation,
          intent_generation,
          grant_epoch,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_reminder_intents
        ORDER BY remind_at ASC, intent_id ASC
        "#,
    )?;
    let rows = statement.query_and_then([], map_reminder_intent_row)?;
    rows.collect()
}

fn persist_scheduled_reminder_registration(
    connection: &Connection,
    registration: NewReminderScheduleRegistration,
) -> Result<StoredReminderScheduleRegistration, StoreError> {
    validate_required(
        crate::StoreValidationField::RegistrationId,
        &registration.registration_id,
    )?;
    validate_required(
        crate::StoreValidationField::ReminderId,
        &registration.reminder_id,
    )?;
    validate_required(
        crate::StoreValidationField::NotificationId,
        &registration.notification_id,
    )?;
    validate_required(crate::StoreValidationField::SpaceId, &registration.space_id)?;
    validate_required(
        crate::StoreValidationField::RoutePath,
        &registration.route_path,
    )?;
    validate_required(
        crate::StoreValidationField::RemindAt,
        &registration.remind_at,
    )?;
    validate_required(
        crate::StoreValidationField::ScheduleGeneration,
        &registration.schedule_generation,
    )?;
    validate_required(
        crate::StoreValidationField::ReadModelGeneration,
        &registration.read_model_generation,
    )?;
    validate_reminder_schedule_registration(&registration)?;

    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundAuthoritySqlPersistScheduledReminderRegistrationCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO background_reminder_schedule_registrations (
          registration_id,
          reminder_id,
          notification_id,
          space_id,
          source_project_id,
          route_path,
          remind_at,
          schedule_generation,
          grant_epoch,
          read_model_generation,
          registration_state,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(registration_id) DO UPDATE SET
          reminder_id = excluded.reminder_id,
          notification_id = excluded.notification_id,
          space_id = excluded.space_id,
          source_project_id = excluded.source_project_id,
          route_path = excluded.route_path,
          remind_at = excluded.remind_at,
          schedule_generation = excluded.schedule_generation,
          grant_epoch = excluded.grant_epoch,
          read_model_generation = excluded.read_model_generation,
          registration_state = excluded.registration_state,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &registration.registration_id,
            &registration.reminder_id,
            &registration.notification_id,
            registration.space_id.as_str(),
            &registration.source_project_id,
            &registration.route_path,
            &registration.remind_at,
            &registration.schedule_generation,
            to_i64(registration.grant_epoch, crate::StoreNumericField::BackgroundAuthoritySqlPersistScheduledReminderRegistrationWriteIntentGrantEpoch)?,
            &registration.read_model_generation,
            reminder_schedule_registration_state_to_sql(
                ReminderScheduleRegistrationState::Scheduled
            ),
            to_i64(now_unix_ms, crate::StoreNumericField::BackgroundAuthoritySqlPersistScheduledReminderRegistrationWriteNowUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::BackgroundAuthoritySqlPersistScheduledReminderRegistrationWriteNowUnixMsStep2)?,
        ],
    )?;
    load_reminder_schedule_registration_from_connection(connection, &registration.registration_id)?
        .ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::ReminderScheduleRegistrationVanishedAfterUpsert,
            )
        })
}

pub(crate) fn load_reminder_schedule_registration_from_connection(
    connection: &Connection,
    registration_id: &str,
) -> Result<Option<StoredReminderScheduleRegistration>, StoreError> {
    validate_required(crate::StoreValidationField::RegistrationId, registration_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          registration_id,
          reminder_id,
          notification_id,
          space_id,
          source_project_id,
          route_path,
          remind_at,
          schedule_generation,
          grant_epoch,
          read_model_generation,
          registration_state,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_reminder_schedule_registrations
        WHERE registration_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![registration_id])?;
    rows.next()?.map(map_registration_row).transpose()
}

pub(crate) fn load_reminder_schedule_registration_by_notification_from_connection(
    connection: &Connection,
    notification_id: &str,
) -> Result<Option<StoredReminderScheduleRegistration>, StoreError> {
    validate_required(crate::StoreValidationField::NotificationId, notification_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          registration_id,
          reminder_id,
          notification_id,
          space_id,
          source_project_id,
          route_path,
          remind_at,
          schedule_generation,
          grant_epoch,
          read_model_generation,
          registration_state,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_reminder_schedule_registrations
        WHERE notification_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![notification_id])?;
    rows.next()?.map(map_registration_row).transpose()
}

pub(crate) fn list_all_reminder_schedule_registrations_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredReminderScheduleRegistration>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT
          registration_id,
          reminder_id,
          notification_id,
          space_id,
          source_project_id,
          route_path,
          remind_at,
          schedule_generation,
          grant_epoch,
          read_model_generation,
          registration_state,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_reminder_schedule_registrations
        ORDER BY reminder_id ASC, registration_id ASC
        "#,
    )?;
    let rows = statement.query_and_then([], map_registration_row)?;
    rows.collect()
}

pub(crate) fn upsert_background_notification_record_to_connection(
    connection: &mut Connection,
    notification: NewBackgroundNotificationRecord,
) -> Result<StoredBackgroundNotificationRecord, StoreError> {
    let transaction = connection.transaction()?;
    let stored = upsert_background_notification_record_in_transaction(&transaction, notification)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_background_notification_record_with_account_notification_to_connection(
    connection: &mut Connection,
    notification: NewBackgroundNotificationRecord,
    account_notification: &crate::AccountNotification,
) -> Result<StoredBackgroundNotificationRecord, StoreError> {
    let transaction = connection.transaction()?;
    crate::account_notifications::insert_account_notification_in_transaction(
        &transaction,
        account_notification,
    )?;
    let stored = upsert_background_notification_record_in_transaction(&transaction, notification)?;
    transaction.commit()?;
    Ok(stored)
}

fn upsert_background_notification_record_in_transaction(
    connection: &Transaction<'_>,
    notification: NewBackgroundNotificationRecord,
) -> Result<StoredBackgroundNotificationRecord, StoreError> {
    validate_required(
        crate::StoreValidationField::NotificationId,
        &notification.notification_id,
    )?;
    if let Some(route_path) = notification.route_path.as_deref() {
        validate_required(crate::StoreValidationField::RoutePath, route_path)?;
    }
    validate_background_notification_record(&notification)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundNotificationRecordInTransactionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO background_notification_journal (
          notification_id,
          reminder_id,
          space_id,
          source_project_id,
          route_path,
          notification_state,
          delivered_at,
          dismissed_at,
          clicked_at,
          cancelled_at,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(notification_id) DO UPDATE SET
          reminder_id = excluded.reminder_id,
          space_id = excluded.space_id,
          source_project_id = excluded.source_project_id,
          route_path = excluded.route_path,
          notification_state = excluded.notification_state,
          delivered_at = excluded.delivered_at,
          dismissed_at = excluded.dismissed_at,
          clicked_at = excluded.clicked_at,
          cancelled_at = excluded.cancelled_at,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &notification.notification_id,
            &notification.reminder_id,
            notification.space_id.as_deref(),
            &notification.source_project_id,
            &notification.route_path,
            background_notification_state_to_sql(notification.notification_state),
            &notification.delivered_at,
            &notification.dismissed_at,
            &notification.clicked_at,
            &notification.cancelled_at,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundNotificationRecordInTransactionWriteNowUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundNotificationRecordInTransactionWriteNowUnixMsStep2
            )?,
        ],
    )?;
    let registration_state = match notification.notification_state {
        BackgroundNotificationState::Pending => ReminderScheduleRegistrationState::Scheduled,
        BackgroundNotificationState::Delivered => ReminderScheduleRegistrationState::Delivered,
        BackgroundNotificationState::Dismissed => ReminderScheduleRegistrationState::Dismissed,
        BackgroundNotificationState::Clicked => ReminderScheduleRegistrationState::Clicked,
        BackgroundNotificationState::Cancelled => ReminderScheduleRegistrationState::Cancelled,
    };
    connection.execute(
        "UPDATE background_reminder_schedule_registrations SET registration_state = ?1, updated_at_unix_ms = ?2 WHERE notification_id = ?3",
        params![reminder_schedule_registration_state_to_sql(registration_state), to_i64(now_unix_ms, crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundNotificationRecordInTransactionWriteNowUnixMsStep3)?, &notification.notification_id],
    )?;
    load_background_notification_record_from_connection(connection, &notification.notification_id)?
        .ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::BackgroundNotificationVanishedAfterUpsert,
            )
        })
}

pub(crate) fn load_background_notification_record_from_connection(
    connection: &Connection,
    notification_id: &str,
) -> Result<Option<StoredBackgroundNotificationRecord>, StoreError> {
    validate_required(crate::StoreValidationField::NotificationId, notification_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          notification_id,
          reminder_id,
          space_id,
          source_project_id,
          route_path,
          notification_state,
          delivered_at,
          dismissed_at,
          clicked_at,
          cancelled_at,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_notification_journal
        WHERE notification_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![notification_id])?;
    rows.next()?.map(map_notification_row).transpose()
}

pub(crate) fn list_all_background_notification_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredBackgroundNotificationRecord>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT
          notification_id,
          reminder_id,
          space_id,
          source_project_id,
          route_path,
          notification_state,
          delivered_at,
          dismissed_at,
          clicked_at,
          cancelled_at,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_notification_journal
        ORDER BY notification_id ASC
        "#,
    )?;
    let rows = statement.query_and_then([], map_notification_row)?;
    rows.collect()
}

pub(crate) fn upsert_background_cleanup_marker_to_connection(
    connection: &Connection,
    marker: NewBackgroundCleanupMarker,
) -> Result<StoredBackgroundCleanupMarker, StoreError> {
    validate_required(crate::StoreValidationField::MarkerId, &marker.marker_id)?;
    validate_required(crate::StoreValidationField::ResourceId, &marker.resource_id)?;
    validate_required(
        crate::StoreValidationField::CleanupReason,
        &marker.cleanup_reason,
    )?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundCleanupMarkerToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO background_cleanup_markers (
          marker_id,
          marker_kind,
          resource_id,
          cleanup_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(marker_id) DO UPDATE SET
          marker_kind = excluded.marker_kind,
          resource_id = excluded.resource_id,
          cleanup_reason = excluded.cleanup_reason,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &marker.marker_id,
            background_cleanup_marker_kind_to_sql(marker.marker_kind),
            &marker.resource_id,
            &marker.cleanup_reason,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundCleanupMarkerToConnectionWriteNowUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::BackgroundAuthoritySqlUpsertBackgroundCleanupMarkerToConnectionWriteNowUnixMsStep2
            )?,
        ],
    )?;
    load_background_cleanup_marker_from_connection(connection, &marker.marker_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::BackgroundCleanupMarkerVanishedAfterUpsert,
        )
    })
}

pub(crate) fn load_background_cleanup_marker_from_connection(
    connection: &Connection,
    marker_id: &str,
) -> Result<Option<StoredBackgroundCleanupMarker>, StoreError> {
    validate_required(crate::StoreValidationField::MarkerId, marker_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          marker_id,
          marker_kind,
          resource_id,
          cleanup_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_cleanup_markers
        WHERE marker_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![marker_id])?;
    rows.next()?.map(map_cleanup_row).transpose()
}

pub(crate) fn list_background_cleanup_markers_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredBackgroundCleanupMarker>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT
          marker_id,
          marker_kind,
          resource_id,
          cleanup_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM background_cleanup_markers
        ORDER BY marker_id ASC
        "#,
    )?;
    let rows = statement.query_and_then([], map_cleanup_row)?;
    rows.collect()
}

pub(crate) fn delete_background_cleanup_marker_from_connection(
    connection: &mut Connection,
    marker_id: &str,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::MarkerId, marker_id)?;
    connection.execute(
        "DELETE FROM background_cleanup_markers WHERE marker_id = ?1",
        params![marker_id],
    )?;
    Ok(())
}

fn map_registration_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredReminderScheduleRegistration, StoreError> {
    Ok(StoredReminderScheduleRegistration {
        registration_id: row.get("registration_id")?,
        reminder_id: row.get("reminder_id")?,
        notification_id: row.get("notification_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        source_project_id: row.get("source_project_id")?,
        route_path: row.get("route_path")?,
        remind_at: row.get("remind_at")?,
        schedule_generation: row.get("schedule_generation")?,
        grant_epoch: from_i64(
            row.get("grant_epoch")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapRegistrationRowReadGrantEpoch,
        )?,
        read_model_generation: row.get("read_model_generation")?,
        registration_state: reminder_schedule_registration_state_from_sql(
            &row.get::<_, String>("registration_state")?,
        )?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapRegistrationRowReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapRegistrationRowReadUpdatedAtUnixMs,
        )?,
    })
}

fn map_reminder_intent_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredBackgroundReminderIntent, StoreError> {
    Ok(StoredBackgroundReminderIntent {
        intent_id: row.get("intent_id")?,
        reminder_id: row.get("reminder_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        source_project_id: row.get("source_project_id")?,
        title: row.get("title")?,
        body: row.get("body")?,
        remind_at: row.get("remind_at")?,
        schedule_generation: row.get("schedule_generation")?,
        intent_generation: row.get("intent_generation")?,
        recurrence_json: row.get("recurrence_json")?,
        grant_epoch: from_i64(
            row.get("grant_epoch")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapReminderIntentRowReadGrantEpoch,
        )?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapReminderIntentRowReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapReminderIntentRowReadUpdatedAtUnixMs,
        )?,
    })
}

fn map_notification_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredBackgroundNotificationRecord, StoreError> {
    Ok(StoredBackgroundNotificationRecord {
        notification_id: row.get("notification_id")?,
        reminder_id: row.get("reminder_id")?,
        space_id: row
            .get::<_, Option<String>>("space_id")
            .map(|value| value.map(Into::into))?,
        source_project_id: row.get("source_project_id")?,
        route_path: row.get("route_path")?,
        notification_state: background_notification_state_from_sql(
            &row.get::<_, String>("notification_state")?,
        )?,
        delivered_at: row.get("delivered_at")?,
        dismissed_at: row.get("dismissed_at")?,
        clicked_at: row.get("clicked_at")?,
        cancelled_at: row.get("cancelled_at")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapNotificationRowReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapNotificationRowReadUpdatedAtUnixMs,
        )?,
    })
}

fn map_cleanup_row(row: &rusqlite::Row<'_>) -> Result<StoredBackgroundCleanupMarker, StoreError> {
    Ok(StoredBackgroundCleanupMarker {
        marker_id: row.get("marker_id")?,
        marker_kind: background_cleanup_marker_kind_from_sql(
            &row.get::<_, String>("marker_kind")?,
        )?,
        resource_id: row.get("resource_id")?,
        cleanup_reason: row.get("cleanup_reason")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapCleanupRowReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::BackgroundAuthoritySqlMapCleanupRowReadUpdatedAtUnixMs,
        )?,
    })
}

pub(crate) fn reminder_schedule_registration_state_to_sql(
    state: ReminderScheduleRegistrationState,
) -> &'static str {
    match state {
        ReminderScheduleRegistrationState::Scheduled => "scheduled",
        ReminderScheduleRegistrationState::Delivered => "delivered",
        ReminderScheduleRegistrationState::Dismissed => "dismissed",
        ReminderScheduleRegistrationState::Clicked => "clicked",
        ReminderScheduleRegistrationState::Cancelled => "cancelled",
    }
}

pub(crate) fn reminder_schedule_registration_state_from_sql(
    value: &str,
) -> Result<ReminderScheduleRegistrationState, StoreError> {
    match value {
        "scheduled" => Ok(ReminderScheduleRegistrationState::Scheduled),
        "delivered" => Ok(ReminderScheduleRegistrationState::Delivered),
        "dismissed" => Ok(ReminderScheduleRegistrationState::Dismissed),
        "clicked" => Ok(ReminderScheduleRegistrationState::Clicked),
        "cancelled" => Ok(ReminderScheduleRegistrationState::Cancelled),
        _ => Err(StoreError::Validation(
            crate::StoreValidationFailure::InvalidReminderScheduleRegistrationState,
        )),
    }
}

pub(crate) fn background_notification_state_to_sql(
    state: BackgroundNotificationState,
) -> &'static str {
    match state {
        BackgroundNotificationState::Pending => "pending",
        BackgroundNotificationState::Delivered => "delivered",
        BackgroundNotificationState::Dismissed => "dismissed",
        BackgroundNotificationState::Clicked => "clicked",
        BackgroundNotificationState::Cancelled => "cancelled",
    }
}

pub(crate) fn background_notification_state_from_sql(
    value: &str,
) -> Result<BackgroundNotificationState, StoreError> {
    match value {
        "pending" => Ok(BackgroundNotificationState::Pending),
        "delivered" => Ok(BackgroundNotificationState::Delivered),
        "dismissed" => Ok(BackgroundNotificationState::Dismissed),
        "clicked" => Ok(BackgroundNotificationState::Clicked),
        "cancelled" => Ok(BackgroundNotificationState::Cancelled),
        _ => Err(StoreError::Validation(
            crate::StoreValidationFailure::InvalidBackgroundNotificationState,
        )),
    }
}

pub(crate) fn background_cleanup_marker_kind_to_sql(
    kind: BackgroundCleanupMarkerKind,
) -> &'static str {
    match kind {
        BackgroundCleanupMarkerKind::FileProviderSession => "file-provider-session",
        BackgroundCleanupMarkerKind::NotificationSession => "notification-session",
        BackgroundCleanupMarkerKind::ReminderRegistration => "reminder-registration",
    }
}

pub(crate) fn background_cleanup_marker_kind_from_sql(
    value: &str,
) -> Result<BackgroundCleanupMarkerKind, StoreError> {
    match value {
        "file-provider-session" => Ok(BackgroundCleanupMarkerKind::FileProviderSession),
        "notification-session" => Ok(BackgroundCleanupMarkerKind::NotificationSession),
        "reminder-registration" => Ok(BackgroundCleanupMarkerKind::ReminderRegistration),
        _ => Err(StoreError::Validation(
            crate::StoreValidationFailure::InvalidBackgroundCleanupMarkerKind,
        )),
    }
}

pub(crate) fn replace_space_reminder_intents_in_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    source_sequence: u64,
    source_accepted_epoch: u64,
    client_mutation_id: &facets_crypto::ClientMutationId,
    intents: Vec<NewBackgroundReminderIntent>,
) -> Result<(), StoreError> {
    let transaction = connection.transaction()?;
    let authority = crate::load_space_authority_record_from_connection(&transaction, space_id)?
        .ok_or(StoreError::ClientMutationConflict)?;
    if authority.accepted_epoch != source_accepted_epoch {
        return Err(StoreError::ClientMutationConflict);
    }
    let previous: Option<i64> = transaction
        .query_row(
            "SELECT source_sequence FROM background_reminder_projections WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    if previous.is_some_and(|previous| previous > source_sequence as i64) {
        return Err(StoreError::ClientMutationConflict);
    }
    replace_scoped_reminder_intents_in_transaction(&transaction, space_id, intents)?;
    transaction.execute(
        "INSERT INTO background_reminder_projections (space_id, source_sequence, client_mutation_id) VALUES (?1, ?2, ?3) ON CONFLICT(space_id) DO UPDATE SET source_sequence=excluded.source_sequence, client_mutation_id=excluded.client_mutation_id",
        params![space_id.as_str(), to_i64(source_sequence, crate::StoreNumericField::BackgroundAuthoritySqlReplaceSpaceReminderIntentsInConnectionWriteSourceSequence)?, client_mutation_id.as_str()],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn schedule_background_reminder_occurrence_in_connection(
    connection: &mut Connection,
    registration: NewReminderScheduleRegistration,
) -> Result<StoredReminderScheduleRegistration, StoreError> {
    let transaction = connection.transaction()?;
    let stored = persist_scheduled_reminder_registration(&transaction, registration)?;
    upsert_background_notification_record_in_transaction(
        &transaction,
        NewBackgroundNotificationRecord {
            notification_id: stored.notification_id.clone(),
            reminder_id: Some(stored.reminder_id.clone()),
            space_id: Some(stored.space_id.clone()),
            source_project_id: stored.source_project_id.clone(),
            route_path: Some(stored.route_path.clone()),
            notification_state: BackgroundNotificationState::Pending,
            delivered_at: None,
            dismissed_at: None,
            clicked_at: None,
            cancelled_at: None,
        },
    )?;
    upsert_background_cleanup_marker_to_connection(
        &transaction,
        NewBackgroundCleanupMarker {
            marker_id: format!("registration:{}", stored.registration_id),
            marker_kind: BackgroundCleanupMarkerKind::ReminderRegistration,
            resource_id: stored.registration_id.clone(),
            cleanup_reason: "scheduled".into(),
        },
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn invalidate_space_reminder_projection_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM background_reminder_intents WHERE space_id = ?1",
        [space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM background_reminder_projections WHERE space_id = ?1",
        [space_id.as_str()],
    )?;
    Ok(())
}
