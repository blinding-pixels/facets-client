use facets_crypto::SqlcipherDatabaseKey;
use rusqlite::Connection;

use crate::StoreError;

pub(crate) fn prepare_sqlcipher_connection(
    connection: &Connection,
    database_key: &SqlcipherDatabaseKey,
) -> Result<(), StoreError> {
    validate_database_key(database_key)?;
    connection
        .pragma_update(None, "key", database_key.expose_passphrase())
        .map_err(|error| StoreError::EncryptionUnavailable {
            cause: crate::StoreEncryptionUnavailableCause::ApplyKey(
                crate::SqliteFailure::from_sqlite_error(&error),
            ),
        })?;
    require_sqlcipher_support(connection)?;
    assert_sqlcipher_key_works(connection)?;
    Ok(())
}

pub(crate) fn validate_database_key(database_key: &SqlcipherDatabaseKey) -> Result<(), StoreError> {
    let passphrase = database_key.expose_passphrase();
    if crate::validation::required_text_is_invalid(passphrase) {
        return Err(StoreError::EmptyEncryptionKey);
    }

    Ok(())
}

pub(crate) fn require_sqlcipher_support(connection: &Connection) -> Result<(), StoreError> {
    let version = connection
        .query_row("PRAGMA cipher_version", [], |row| row.get::<_, String>(0))
        .map_err(|error| StoreError::EncryptionUnavailable {
            cause: crate::StoreEncryptionUnavailableCause::ReadCipherVersion(
                crate::SqliteFailure::from_sqlite_error(&error),
            ),
        })?;
    if version.trim().is_empty() {
        return Err(StoreError::EncryptionUnavailable {
            cause: crate::StoreEncryptionUnavailableCause::EmptyCipherVersion,
        });
    }

    Ok(())
}

pub(crate) fn assert_sqlcipher_key_works(connection: &Connection) -> Result<(), StoreError> {
    connection
        .query_row("SELECT count(*) FROM sqlite_master", [], |row| {
            row.get::<_, i64>(0)
        })
        .map(|_| ())
        .map_err(|error| match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => StoreError::InvalidEncryptionKey,
            _ => StoreError::from(error),
        })
}

pub(crate) fn enable_sqlite_foreign_keys(connection: &Connection) -> Result<(), StoreError> {
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}
