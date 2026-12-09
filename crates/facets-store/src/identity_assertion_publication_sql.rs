use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension};

use crate::PendingLinkCountersignature;
use crate::{
    from_i64, to_i64, validate_account_subject, validate_device_id,
    IdentityAssertionPublicationStatus, NewIdentityAssertionPublicationIntent, StoreError,
    StoredIdentityAssertionPublicationState,
};

pub(crate) fn ensure_identity_assertion_publication_intent_in_connection(
    connection: &mut Connection,
    intent: NewIdentityAssertionPublicationIntent,
) -> Result<StoredIdentityAssertionPublicationState, StoreError> {
    validate_identity_assertion_publication_intent(&intent)?;
    if let Some(existing) = load_identity_assertion_publication_state_from_connection(
        connection,
        &intent.account_subject,
    )? {
        if existing.device_id != intent.device_id {
            return Err(StoreError::InvalidLocalAccountState);
        }
        return Ok(existing);
    }

    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::IdentityAssertionPublicationSqlEnsureIdentityAssertionPublicationIntentInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO identity_assertion_publication_state
          (account_subject, device_id, status, attempt_count, last_error_reason,
           created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms)
        VALUES (?1, ?2, ?3, 0, NULL, ?4, ?4, NULL)
        "#,
        params![
            &intent.account_subject,
            &intent.device_id,
            IdentityAssertionPublicationStatus::Pending.as_str(),
            to_i64(now, crate::StoreNumericField::IdentityAssertionPublicationSqlEnsureIdentityAssertionPublicationIntentInConnectionWriteNow)?,
        ],
    )?;
    Ok(StoredIdentityAssertionPublicationState {
        account_subject: intent.account_subject,
        device_id: intent.device_id,
        status: IdentityAssertionPublicationStatus::Pending,
        attempt_count: 0,
        last_error_reason: None,
        created_at_unix_ms: now,
        updated_at_unix_ms: now,
        published_at_unix_ms: None,
        next_attempt_unix_ms: None,
        pending_countersignature: None,
    })
}

pub(crate) fn delete_identity_assertion_publication_state_for_device_in_connection(
    connection: &Connection,
    account_subject: &str,
    device_id: &str,
) -> Result<(), StoreError> {
    validate_account_subject(account_subject)?;
    validate_device_id(device_id)?;
    connection.execute(
        "DELETE FROM identity_assertion_publication_state
         WHERE account_subject = ?1
           AND device_id = ?2",
        params![account_subject, device_id],
    )?;
    Ok(())
}

pub(crate) fn load_identity_assertion_publication_state_from_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError> {
    validate_account_subject(account_subject)?;
    connection
        .query_row(
            r#"
            SELECT account_subject, device_id, status, attempt_count, last_error_reason,
                   created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms,
                   pending_countersignature_clerk_subject_id,
                   pending_countersignature_authority_generation,
                   pending_countersignature_issued_at_unix_ms,
                   pending_countersignature_token,
                   pending_countersignature_link_challenge_id,
                   next_attempt_unix_ms
            FROM identity_assertion_publication_state
            WHERE account_subject = ?1
            "#,
            params![account_subject],
            row_to_identity_assertion_publication_state,
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) fn mark_identity_assertion_publication_failed_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    reason: &str,
    next_attempt_unix_ms: Option<u64>,
) -> Result<StoredIdentityAssertionPublicationState, StoreError> {
    validate_account_subject(account_subject)?;
    validate_error_reason(reason)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::IdentityAssertionPublicationSqlMarkIdentityAssertionPublicationFailedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE identity_assertion_publication_state
        SET status = ?1,
            attempt_count = attempt_count + 1,
            last_error_reason = ?2,
            updated_at_unix_ms = ?3,
            published_at_unix_ms = NULL,
            next_attempt_unix_ms = ?5
        WHERE account_subject = ?4
          AND status IN ('pending', 'failed')
        "#,
        params![
            IdentityAssertionPublicationStatus::Failed.as_str(),
            reason,
            to_i64(now, crate::StoreNumericField::IdentityAssertionPublicationSqlMarkIdentityAssertionPublicationFailedInConnectionWriteNow)?,
            account_subject,
            next_attempt_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::IdentityAssertionPublicationSqlMarkIdentityAssertionPublicationFailedInConnectionWriteNextAttempt))
                .transpose()?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    load_identity_assertion_publication_state_from_connection(connection, account_subject)?
        .ok_or(StoreError::InvalidLocalAccountState)
}

pub(crate) fn mark_identity_assertion_publication_published_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    sent_link_challenge_id: Option<&str>,
    sent_compact_jws_token: Option<&str>,
) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError> {
    validate_account_subject(account_subject)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::IdentityAssertionPublicationSqlMarkIdentityAssertionPublicationPublishedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE identity_assertion_publication_state
        SET status = ?1,
            last_error_reason = NULL,
            updated_at_unix_ms = ?2,
            published_at_unix_ms = COALESCE(published_at_unix_ms, ?2),
            next_attempt_unix_ms = NULL
        WHERE account_subject = ?3
          AND status IN ('pending', 'failed', 'published')
          AND pending_countersignature_link_challenge_id IS ?4
          AND pending_countersignature_token IS ?5
        "#,
        params![
            IdentityAssertionPublicationStatus::Published.as_str(),
            to_i64(now, crate::StoreNumericField::IdentityAssertionPublicationSqlMarkIdentityAssertionPublicationPublishedInConnectionWriteNow)?,
            account_subject,
            sent_link_challenge_id,
            sent_compact_jws_token,
        ],
    )?;
    if changed != 1 {
        return if load_identity_assertion_publication_state_from_connection(
            connection,
            account_subject,
        )?
        .is_some()
        {
            Ok(None)
        } else {
            Err(StoreError::InvalidLocalAccountState)
        };
    }
    load_identity_assertion_publication_state_from_connection(connection, account_subject)?
        .ok_or(StoreError::InvalidLocalAccountState)
        .map(Some)
}

fn row_to_identity_assertion_publication_state(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredIdentityAssertionPublicationState> {
    Ok(StoredIdentityAssertionPublicationState {
        account_subject: row.get(0)?,
        device_id: row.get(1)?,
        status: IdentityAssertionPublicationStatus::from_label(row.get::<_, String>(2)?.as_str())
            .map_err(rusqlite::Error::from)?,
        attempt_count: from_i64(row.get(3)?, crate::StoreNumericField::IdentityAssertionPublicationSqlRowToIdentityAssertionPublicationStateReadColumn3).map_err(rusqlite::Error::from)?,
        last_error_reason: row.get(4)?,
        created_at_unix_ms: from_i64(row.get(5)?, crate::StoreNumericField::IdentityAssertionPublicationSqlRowToIdentityAssertionPublicationStateReadColumn5).map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(row.get(6)?, crate::StoreNumericField::IdentityAssertionPublicationSqlRowToIdentityAssertionPublicationStateReadColumn6).map_err(rusqlite::Error::from)?,
        published_at_unix_ms: row
            .get::<_, Option<i64>>(7)?
            .map(|value| from_i64(value, crate::StoreNumericField::IdentityAssertionPublicationSqlRowToIdentityAssertionPublicationStateReadValue))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        next_attempt_unix_ms: row
            .get::<_, Option<i64>>(13)?
            .map(|value| from_i64(value, crate::StoreNumericField::IdentityAssertionPublicationSqlRowToIdentityAssertionPublicationStateReadNextAttempt))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        pending_countersignature: pending_link_countersignature_from_row(row)?,
    })
}

fn validate_identity_assertion_publication_intent(
    intent: &NewIdentityAssertionPublicationIntent,
) -> Result<(), StoreError> {
    validate_account_subject(&intent.account_subject)?;
    validate_device_id(&intent.device_id)?;
    Ok(())
}

fn validate_error_reason(reason: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(reason) {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}

fn pending_link_countersignature_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<Option<PendingLinkCountersignature>> {
    let Some(clerk_subject_id) = row.get::<_, Option<String>>(8)? else {
        return Ok(None);
    };
    let link_challenge_id = row
        .get::<_, Option<String>>(12)?
        .ok_or_else(|| rusqlite::Error::from(StoreError::InvalidLocalAccountState))?;
    let authority_generation = row
        .get::<_, Option<i64>>(9)?
        .map(|value| from_i64(value, crate::StoreNumericField::IdentityAssertionPublicationSqlPendingLinkCountersignatureFromRowReadValue))
        .transpose()
        .map_err(rusqlite::Error::from)?
        .ok_or_else(|| rusqlite::Error::from(StoreError::InvalidLocalAccountState))?;
    let issued_at_unix_ms = row
        .get::<_, Option<i64>>(10)?
        .map(|value| from_i64(value, crate::StoreNumericField::IdentityAssertionPublicationSqlPendingLinkCountersignatureFromRowReadValueStep2))
        .transpose()
        .map_err(rusqlite::Error::from)?
        .ok_or_else(|| rusqlite::Error::from(StoreError::InvalidLocalAccountState))?;
    Ok(Some(PendingLinkCountersignature {
        link_challenge_id,
        clerk_subject_id,
        authority_generation,
        issued_at_unix_ms,
        compact_jws_token: row.get::<_, Option<String>>(11)?,
    }))
}

pub(crate) fn record_pending_link_countersignature_request_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    pending: &PendingLinkCountersignature,
) -> Result<(), StoreError> {
    validate_account_subject(account_subject)?;
    if required_text_is_invalid(&pending.link_challenge_id)
        || required_text_is_invalid(&pending.clerk_subject_id)
        || pending.authority_generation == 0
        || pending.issued_at_unix_ms == 0
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::IdentityAssertionPublicationSqlRecordPendingLinkCountersignatureRequestInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE identity_assertion_publication_state
        SET pending_countersignature_clerk_subject_id = ?1,
            pending_countersignature_authority_generation = ?2,
            pending_countersignature_issued_at_unix_ms = ?3,
            pending_countersignature_token = NULL,
            pending_countersignature_link_challenge_id = ?4,
            updated_at_unix_ms = MAX(?5, created_at_unix_ms)
        WHERE account_subject = ?6
        "#,
        params![
            pending.clerk_subject_id.trim(),
            to_i64(pending.authority_generation, crate::StoreNumericField::IdentityAssertionPublicationSqlRecordPendingLinkCountersignatureRequestInConnectionWritePendingAuthorityGeneration)?,
            to_i64(pending.issued_at_unix_ms, crate::StoreNumericField::IdentityAssertionPublicationSqlRecordPendingLinkCountersignatureRequestInConnectionWritePendingIssuedAtUnixMs)?,
            pending.link_challenge_id.trim(),
            to_i64(now, crate::StoreNumericField::IdentityAssertionPublicationSqlRecordPendingLinkCountersignatureRequestInConnectionWriteNow)?,
            account_subject,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}

pub(crate) fn record_link_minted_countersignature_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    link_challenge_id: &str,
    compact_jws_token: &str,
) -> Result<(), StoreError> {
    validate_account_subject(account_subject)?;
    if required_text_is_invalid(compact_jws_token) || required_text_is_invalid(link_challenge_id) {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::IdentityAssertionPublicationSqlRecordLinkMintedCountersignatureInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE identity_assertion_publication_state
        SET pending_countersignature_token = ?1,
            status = ?2,
            last_error_reason = NULL,
            published_at_unix_ms = NULL,
            next_attempt_unix_ms = NULL,
            updated_at_unix_ms = MAX(?3, created_at_unix_ms)
        WHERE account_subject = ?4
          AND pending_countersignature_clerk_subject_id IS NOT NULL
          AND pending_countersignature_link_challenge_id = ?5
        "#,
        params![
            compact_jws_token.trim(),
            IdentityAssertionPublicationStatus::Pending.as_str(),
            to_i64(now, crate::StoreNumericField::IdentityAssertionPublicationSqlRecordLinkMintedCountersignatureInConnectionWriteNow)?,
            account_subject,
            link_challenge_id.trim(),
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}
