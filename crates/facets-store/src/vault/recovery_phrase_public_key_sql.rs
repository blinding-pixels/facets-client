use rusqlite::{params, Connection, OptionalExtension};

use crate::StoreError;

pub(crate) fn save_recovery_phrase_public_key_in_connection(
    connection: &Connection,
    account_subject: &str,
    public_key: &[u8],
) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if public_key.len() != facets_crypto::RECOVERY_PHRASE_PUBLIC_KEY_BYTES {
        return Err(StoreError::InvalidLocalAccountState);
    }
    connection.execute(
        "INSERT INTO recovery_phrase_public_keys (account_subject, public_key) VALUES (?1, ?2)
         ON CONFLICT(account_subject) DO UPDATE SET public_key = excluded.public_key",
        params![account_subject, public_key],
    )?;
    Ok(())
}

pub(crate) fn load_recovery_phrase_public_key_from_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    connection
        .query_row(
            "SELECT public_key FROM recovery_phrase_public_keys WHERE account_subject = ?1",
            params![account_subject],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(StoreError::from)
}
