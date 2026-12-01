use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, StoreError};

pub(crate) fn record_recipient_join_attempt_in_connection(
    connection: &Connection,
    attempted_at_unix_ms: u64,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO recipient_join_poll (poll_id, last_attempt_unix_ms) VALUES (1, ?1)
         ON CONFLICT(poll_id) DO UPDATE SET last_attempt_unix_ms = excluded.last_attempt_unix_ms",
        params![to_i64(
            attempted_at_unix_ms,
            crate::StoreNumericField::SqliteStoresRecipientJoinPollStoreRecordAttemptWriteAttemptedAt,
        )?],
    )?;
    Ok(())
}

pub(crate) fn load_recipient_join_last_attempt_from_connection(
    connection: &Connection,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT last_attempt_unix_ms FROM recipient_join_poll WHERE poll_id = 1",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SqliteStoresRecipientJoinPollStoreLoadLastAttemptReadValue,
            )
        })
        .transpose()
}

pub(crate) fn schedule_recipient_join_poll_in_connection(
    connection: &Connection,
    next_attempt_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO recipient_join_poll (poll_id, next_attempt_unix_ms) VALUES (1, ?1)
         ON CONFLICT(poll_id) DO UPDATE SET next_attempt_unix_ms = excluded.next_attempt_unix_ms",
        params![next_attempt_unix_ms
            .map(|value| {
                to_i64(
                    value,
                    crate::StoreNumericField::SqliteStoresRecipientJoinPollStoreScheduleWriteNextAttempt,
                )
            })
            .transpose()?],
    )?;
    Ok(())
}
