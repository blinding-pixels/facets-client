use rusqlite::{params, Connection};

use crate::{to_i64, validate_space_id, StoreError};

pub(crate) fn list_capture_spaces_most_recent_first_from_connection(
    connection: &Connection,
) -> Result<Vec<String>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT space_id
         FROM host_space_structure
         WHERE is_visible = 1
         ORDER BY (last_captured_at_unix_ms IS NULL) ASC,
                  last_captured_at_unix_ms DESC,
                  created_at_unix_ms ASC,
                  space_id ASC",
    )?;
    let space_ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(space_ids)
}

pub(crate) fn record_capture_into_space_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    let captured_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SpacesCaptureDefaultSqlRecordCaptureIntoSpaceToConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        "UPDATE host_space_structure
         SET last_captured_at_unix_ms = ?2
         WHERE space_id = ?1 AND is_visible = 1",
        params![
            space_id.as_str(),
            to_i64(
                captured_at_unix_ms,
                crate::StoreNumericField::SpacesCaptureDefaultSqlRecordCaptureIntoSpaceToConnectionWriteCapturedAtUnixMs
            )?
        ],
    )?;
    if changed == 0 {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::CaptureDefaultSpaceUnknown,
        ));
    }
    Ok(())
}
