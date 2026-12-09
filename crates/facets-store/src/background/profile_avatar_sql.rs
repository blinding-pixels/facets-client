use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{
    from_i64, to_i64, validate_loaded_local_profile_avatar_asset,
    validate_new_local_profile_avatar_asset, NewLocalProfileAvatarAsset, StoreError,
    StoredLocalProfileAvatarAsset,
};

pub(crate) fn save_local_profile_avatar_asset_to_connection(
    connection: &mut Connection,
    asset: NewLocalProfileAvatarAsset,
) -> Result<StoredLocalProfileAvatarAsset, StoreError> {
    validate_new_local_profile_avatar_asset(&asset)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing =
        load_local_profile_avatar_asset_from_connection(&transaction, &asset.account_id)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundProfileAvatarSqlSaveLocalProfileAvatarAssetToConnectionCheckClock, prior_cause: None })?;
    let created_at = existing
        .as_ref()
        .map_or(now, |existing| existing.created_at_unix_ms);
    transaction.execute(
        r#"
        INSERT INTO local_profile_avatar_assets
          (account_id, asset_id, original_media_type, original_bytes,
           normalized_media_type, normalized_bytes, normalized_sha256_hex,
           crop_x_bps, crop_y_bps, crop_size_bps,
           created_at_unix_ms, updated_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(account_id) DO UPDATE SET
          asset_id = excluded.asset_id,
          original_media_type = excluded.original_media_type,
          original_bytes = excluded.original_bytes,
          normalized_media_type = excluded.normalized_media_type,
          normalized_bytes = excluded.normalized_bytes,
          normalized_sha256_hex = excluded.normalized_sha256_hex,
          crop_x_bps = excluded.crop_x_bps,
          crop_y_bps = excluded.crop_y_bps,
          crop_size_bps = excluded.crop_size_bps,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &asset.account_id,
            &asset.asset_id,
            &asset.original_media_type,
            &asset.original_bytes,
            &asset.normalized_media_type,
            &asset.normalized_bytes,
            &asset.normalized_sha256_hex,
            i64::from(asset.crop_x_bps),
            i64::from(asset.crop_y_bps),
            i64::from(asset.crop_size_bps),
            to_i64(created_at, crate::StoreNumericField::BackgroundProfileAvatarSqlSaveLocalProfileAvatarAssetToConnectionWriteCreatedAt)?,
            to_i64(now, crate::StoreNumericField::BackgroundProfileAvatarSqlSaveLocalProfileAvatarAssetToConnectionWriteNow)?,
        ],
    )?;
    let stored = load_local_profile_avatar_asset_from_connection(&transaction, &asset.account_id)?
        .ok_or(StoreError::InvalidLocalAccountState)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_local_profile_avatar_asset_from_connection(
    connection: &Connection,
    account_id: &str,
) -> Result<Option<StoredLocalProfileAvatarAsset>, StoreError> {
    if required_text_is_invalid(account_id) {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let raw = connection
        .query_row(
            r#"
            SELECT account_id, asset_id, original_media_type, original_bytes,
                   normalized_media_type, normalized_bytes, normalized_sha256_hex,
                   crop_x_bps, crop_y_bps, crop_size_bps,
                   created_at_unix_ms, updated_at_unix_ms
            FROM local_profile_avatar_assets
            WHERE account_id = ?1
            "#,
            params![account_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, i64>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                ))
            },
        )
        .optional()?;
    raw.map(
        |(
            account_id,
            asset_id,
            original_media_type,
            original_bytes,
            normalized_media_type,
            normalized_bytes,
            normalized_sha256_hex,
            crop_x_bps,
            crop_y_bps,
            crop_size_bps,
            created_at_unix_ms,
            updated_at_unix_ms,
        )| {
            validate_loaded_local_profile_avatar_asset(StoredLocalProfileAvatarAsset {
                account_id,
                asset_id,
                original_media_type,
                original_bytes,
                normalized_media_type,
                normalized_bytes,
                normalized_sha256_hex,
                crop_x_bps: u16::try_from(crop_x_bps)
                    .map_err(|std::num::TryFromIntError { .. }| StoreError::InvalidLocalAccountState)?,
                crop_y_bps: u16::try_from(crop_y_bps)
                    .map_err(|std::num::TryFromIntError { .. }| StoreError::InvalidLocalAccountState)?,
                crop_size_bps: u16::try_from(crop_size_bps)
                    .map_err(|std::num::TryFromIntError { .. }| StoreError::InvalidLocalAccountState)?,
                created_at_unix_ms: from_i64(created_at_unix_ms, crate::StoreNumericField::BackgroundProfileAvatarSqlLoadLocalProfileAvatarAssetFromConnectionReadCreatedAtUnixMs)?,
                updated_at_unix_ms: from_i64(updated_at_unix_ms, crate::StoreNumericField::BackgroundProfileAvatarSqlLoadLocalProfileAvatarAssetFromConnectionReadUpdatedAtUnixMs)?,
            })
        },
    )
    .transpose()
}

pub(crate) fn delete_local_profile_avatar_asset_from_connection(
    connection: &Connection,
    account_id: &str,
) -> Result<(), StoreError> {
    if required_text_is_invalid(account_id) {
        return Err(StoreError::InvalidLocalAccountState);
    }
    connection.execute(
        "DELETE FROM local_profile_avatar_assets WHERE account_id = ?1",
        params![account_id],
    )?;
    Ok(())
}
