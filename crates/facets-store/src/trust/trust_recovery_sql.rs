use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    from_i64, to_i64, validate_loaded_trust_recovery_notice, validate_new_trust_recovery_notice,
    NewTrustRecoveryNotice, StoreError, StoredTrustRecoveryNotice, TrustRecoveryNoticeKind,
};

pub(crate) fn save_trust_recovery_notice_to_connection(
    connection: &mut Connection,
    notice: NewTrustRecoveryNotice,
) -> Result<StoredTrustRecoveryNotice, StoreError> {
    save_trust_recovery_notice_in_connection(connection, notice)
}

pub(crate) fn save_trust_recovery_notice_in_connection(
    connection: &Connection,
    notice: NewTrustRecoveryNotice,
) -> Result<StoredTrustRecoveryNotice, StoreError> {
    validate_new_trust_recovery_notice(&notice)?;
    connection.execute(
        "INSERT INTO trust_recovery_notices
          (notice_id, owner_account_subject, subject_account_id, notice_kind,
           authority_generation, recovery_pin_entry_id, created_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            &notice.notice_id,
            &notice.owner_account_subject,
            &notice.subject_account_id,
            notice.notice_kind.as_str(),
            to_i64(notice.authority_generation, crate::StoreNumericField::TrustTrustRecoverySqlSaveTrustRecoveryNoticeInConnectionWriteNoticeAuthorityGeneration)?,
            &notice.recovery_pin_entry_id,
            to_i64(notice.created_at_unix_ms, crate::StoreNumericField::TrustTrustRecoverySqlSaveTrustRecoveryNoticeInConnectionWriteNoticeCreatedAtUnixMs)?,
        ],
    )?;
    load_trust_recovery_notice_by_id(connection, &notice.notice_id)?
        .ok_or(StoreError::InvalidTrustPinState)
}

pub(crate) fn load_trust_recovery_notices_from_connection(
    connection: &Connection,
    owner_account_subject: &str,
    subject_account_id: &str,
) -> Result<Vec<StoredTrustRecoveryNotice>, StoreError> {
    crate::validate_account_subject(owner_account_subject)?;
    crate::validate_account_subject(subject_account_id)?;
    let mut statement = connection.prepare(
        "SELECT notice_id, owner_account_subject, subject_account_id, notice_kind,
                authority_generation, recovery_pin_entry_id, created_at_unix_ms
         FROM trust_recovery_notices
         WHERE owner_account_subject = ?1 AND subject_account_id = ?2
         ORDER BY created_at_unix_ms ASC, notice_id ASC",
    )?;
    let rows = statement.query_map(params![owner_account_subject, subject_account_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, i64>(6)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_trust_recovery_notice_from_raw)
        .collect()
}

fn load_trust_recovery_notice_by_id(
    connection: &Connection,
    notice_id: &str,
) -> Result<Option<StoredTrustRecoveryNotice>, StoreError> {
    let raw = connection
        .query_row(
            "SELECT notice_id, owner_account_subject, subject_account_id, notice_kind,
                    authority_generation, recovery_pin_entry_id, created_at_unix_ms
             FROM trust_recovery_notices
             WHERE notice_id = ?1",
            params![notice_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            },
        )
        .optional()?;
    raw.map(stored_trust_recovery_notice_from_raw).transpose()
}

fn stored_trust_recovery_notice_from_raw(
    raw: (String, String, String, String, i64, String, i64),
) -> Result<StoredTrustRecoveryNotice, StoreError> {
    let notice = StoredTrustRecoveryNotice {
        notice_id: raw.0,
        owner_account_subject: raw.1,
        subject_account_id: raw.2,
        notice_kind: TrustRecoveryNoticeKind::from_str(&raw.3)?,
        authority_generation: from_i64(
            raw.4,
            crate::StoreNumericField::TrustTrustRecoverySqlStoredTrustRecoveryNoticeFromRawReadRaw4,
        )?,
        recovery_pin_entry_id: raw.5,
        created_at_unix_ms: from_i64(
            raw.6,
            crate::StoreNumericField::TrustTrustRecoverySqlStoredTrustRecoveryNoticeFromRawReadRaw6,
        )?,
    };
    validate_loaded_trust_recovery_notice(notice)
}
