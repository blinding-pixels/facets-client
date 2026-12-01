use rusqlite::{params, Connection, OptionalExtension};

use crate::{to_i64, StoreError};

fn stored_member_key_generation_out_of_range(_: std::num::TryFromIntError) -> StoreError {
    StoreError::InvalidSpaceAuthorityState {
        cause: crate::StoreSpaceAuthorityCause::Direct,
    }
}

pub(crate) fn load_space_member_key_generation_from_connection(
    connection: &Connection,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT member_key_generation FROM space_member_key_generations
             WHERE vault_id = ?1 AND space_id = ?2",
            params![vault_id, space_id.as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|generation| {
            u64::try_from(generation).map_err(stored_member_key_generation_out_of_range)
        })
        .transpose()
}

pub(crate) fn save_space_member_key_generation_to_connection(
    connection: &Connection,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
    member_key_generation: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    if vault_id.trim().is_empty() || space_id.as_str().trim().is_empty() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    connection.execute(
        "INSERT INTO space_member_key_generations
           (vault_id, space_id, member_key_generation, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(vault_id, space_id) DO UPDATE SET
           ended_authority_state = CASE
             WHEN space_member_key_generations.member_key_generation = excluded.member_key_generation
             THEN space_member_key_generations.ended_authority_state
             ELSE NULL
           END,
           member_key_generation = excluded.member_key_generation,
           updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            vault_id,
            space_id.as_str(),
            to_i64(member_key_generation, crate::StoreNumericField::SpacesSpaceMemberKeyGenerationSqlSaveSpaceMemberKeyGenerationToConnectionWriteMemberKeyGeneration)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceMemberKeyGenerationSqlSaveSpaceMemberKeyGenerationToConnectionWriteNowUnixMs)?
        ],
    )?;
    Ok(())
}

pub(crate) fn record_space_membership_ended_in_connection(
    connection: &Connection,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
    member_key_generation: u64,
    ended: crate::SpaceAuthorityState,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    if !matches!(
        ended,
        crate::SpaceAuthorityState::Revoked | crate::SpaceAuthorityState::Closed
    ) {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    save_space_member_key_generation_to_connection(
        connection,
        vault_id,
        space_id,
        member_key_generation,
        now_unix_ms,
    )?;
    connection.execute(
        "UPDATE space_member_key_generations SET ended_authority_state = ?3
         WHERE vault_id = ?1 AND space_id = ?2",
        params![vault_id, space_id.as_str(), ended.as_str()],
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        connection,
        facets_crypto::AccountSealedRecordKind::SpaceDirectory,
    )
}

pub(crate) fn load_ended_space_memberships_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Vec<(facets_sync::SpaceId, crate::SpaceAuthorityState)>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT space_id, ended_authority_state FROM space_member_key_generations
         WHERE vault_id = ?1 AND ended_authority_state IS NOT NULL
         ORDER BY space_id",
    )?;
    let rows = statement
        .query_map(params![vault_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(space_id, ended)| {
            Ok((
                facets_sync::SpaceId::from(space_id),
                crate::SpaceAuthorityState::from_str(&ended)?,
            ))
        })
        .collect()
}
