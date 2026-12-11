use rusqlite::{params, Connection, OptionalExtension};
use zeroize::Zeroizing;

use crate::{to_i64, StoreError, StoreNumericField};

pub struct NewFileShareLink {
    pub share_id: String,
    pub space_id: String,
    pub scope_id: String,
    pub file_id: String,
    pub link_secret: Zeroizing<Vec<u8>>,
    pub has_password: bool,
    pub create_request_json: String,
    pub retry_after_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileShareWork {
    Create {
        share_id: String,
        scope_id: String,
        create_request_json: String,
        retry_count: u32,
    },
    Revoke {
        client_mutation_id: String,
        scope_id: String,
        target: FileShareRevocationTarget,
        retry_count: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileShareRevocationTarget {
    Share(String),
    File(String),
}

pub struct StoredFileShareLinkSecret {
    pub link_secret: Zeroizing<Vec<u8>>,
    pub has_password: bool,
    pub confirmed: bool,
}

pub(crate) fn insert_file_share_link_in_connection(
    connection: &Connection,
    link: &NewFileShareLink,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO made_share_links
           (share_id, space_id, scope_id, file_id, link_secret, has_password, pending_create_request,
            next_retry_after_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            link.share_id,
            link.space_id,
            link.scope_id,
            link.file_id,
            link.link_secret.as_slice(),
            link.has_password,
            link.create_request_json,
            to_i64(link.retry_after_unix_ms, StoreNumericField::FileShareLinksWriteFirstRetry)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn settle_file_share_create_in_connection(
    connection: &Connection,
    share_id: &str,
    expires_at_unix_seconds: Option<i64>,
) -> Result<(), StoreError> {
    match expires_at_unix_seconds {
        Some(expires_at) => connection.execute(
            "UPDATE made_share_links
             SET pending_create_request = NULL, expires_at_unix_seconds = ?2,
                 retry_count = 0, next_retry_after_unix_ms = NULL
             WHERE share_id = ?1",
            params![share_id, expires_at],
        )?,
        None => connection.execute(
            "DELETE FROM made_share_links WHERE share_id = ?1",
            params![share_id],
        )?,
    };
    Ok(())
}

pub(crate) fn load_file_share_link_secret_from_connection(
    connection: &Connection,
    share_id: &str,
) -> Result<Option<StoredFileShareLinkSecret>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT link_secret, has_password, pending_create_request IS NULL
             FROM made_share_links WHERE share_id = ?1",
            params![share_id],
            |row| {
                Ok(StoredFileShareLinkSecret {
                    link_secret: Zeroizing::new(row.get(0)?),
                    has_password: row.get(1)?,
                    confirmed: row.get(2)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn list_file_share_link_ids_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Vec<String>, StoreError> {
    let mut statement = connection
        .prepare("SELECT share_id FROM made_share_links WHERE file_id = ?1 ORDER BY share_id")?;
    let ids = statement
        .query_map(params![file_id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

pub(crate) fn list_file_share_revocation_targets_from_connection(
    connection: &Connection,
    scope_id: &str,
) -> Result<Vec<FileShareRevocationTarget>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT share_id, file_id FROM share_link_revocations
         WHERE scope_id = ?1 ORDER BY client_mutation_id",
    )?;
    let targets = statement
        .query_map(params![scope_id], |row| {
            revocation_target(row.get(0)?, row.get(1)?)
        })?
        .collect::<Result<_, _>>()?;
    Ok(targets)
}

fn revocation_target(
    share_id: Option<String>,
    file_id: Option<String>,
) -> rusqlite::Result<FileShareRevocationTarget> {
    match (share_id, file_id) {
        (Some(share_id), None) => Ok(FileShareRevocationTarget::Share(share_id)),
        (None, Some(file_id)) => Ok(FileShareRevocationTarget::File(file_id)),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

pub(crate) fn enqueue_file_share_revocation_in_connection(
    connection: &Connection,
    client_mutation_id: &str,
    scope_id: &str,
    target: &FileShareRevocationTarget,
) -> Result<(), StoreError> {
    let (share_id, file_id) = match target {
        FileShareRevocationTarget::Share(share_id) => (Some(share_id), None),
        FileShareRevocationTarget::File(file_id) => (None, Some(file_id)),
    };
    connection.execute(
        "INSERT INTO share_link_revocations (client_mutation_id, scope_id, share_id, file_id)
         SELECT ?1, ?2, ?3, ?4
         WHERE NOT EXISTS (
           SELECT 1 FROM share_link_revocations
           WHERE scope_id = ?2 AND share_id IS ?3 AND file_id IS ?4
         )
         ON CONFLICT (client_mutation_id) DO NOTHING",
        params![client_mutation_id, scope_id, share_id, file_id],
    )?;
    Ok(())
}

pub(crate) fn forget_expired_made_share_links_in_connection(
    connection: &Connection,
    now_unix_seconds: i64,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM made_share_links WHERE expires_at_unix_seconds <= ?1",
        params![now_unix_seconds],
    )?;
    Ok(())
}

pub(crate) fn file_share_work_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!("COALESCE({row}.next_retry_after_unix_ms, {now})")
}

pub(crate) fn file_share_links_due_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.pending_create_request IS NOT NULL THEN {due} END)",
        due = file_share_work_due_at(row, now, lease),
    )
}

pub(crate) fn list_due_file_share_work_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<FileShareWork>, StoreError> {
    let now = to_i64(now_unix_ms, StoreNumericField::FileShareLinksReadNow)?;
    let mut creates = connection.prepare(
        "SELECT share_id, scope_id, pending_create_request, retry_count FROM made_share_links
         WHERE pending_create_request IS NOT NULL
           AND COALESCE(next_retry_after_unix_ms, ?1) <= ?1
         ORDER BY share_id",
    )?;
    let mut work = creates
        .query_map(params![now], |row| {
            Ok(FileShareWork::Create {
                share_id: row.get(0)?,
                scope_id: row.get(1)?,
                create_request_json: row.get(2)?,
                retry_count: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut revocations = connection.prepare(
        "SELECT client_mutation_id, scope_id, share_id, file_id, retry_count
         FROM share_link_revocations
         WHERE COALESCE(next_retry_after_unix_ms, ?1) <= ?1
         ORDER BY client_mutation_id",
    )?;
    work.extend(
        revocations
            .query_map(params![now], |row| {
                Ok(FileShareWork::Revoke {
                    client_mutation_id: row.get(0)?,
                    scope_id: row.get(1)?,
                    target: revocation_target(row.get(2)?, row.get(3)?)?,
                    retry_count: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?,
    );
    Ok(work)
}

pub(crate) fn settle_file_share_work_in_connection(
    connection: &Connection,
    work: &FileShareWork,
    next_retry_after_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    let next = next_retry_after_unix_ms
        .map(|next| to_i64(next, StoreNumericField::FileShareLinksWriteNextRetry))
        .transpose()?;
    match (work, next) {
        (FileShareWork::Create { share_id, .. }, Some(next)) => connection.execute(
            "UPDATE made_share_links SET retry_count = retry_count + 1, next_retry_after_unix_ms = ?2
             WHERE share_id = ?1 AND pending_create_request IS NOT NULL",
            params![share_id, next],
        )?,
        (FileShareWork::Create { share_id, .. }, None) => connection.execute(
            "DELETE FROM made_share_links WHERE share_id = ?1 AND pending_create_request IS NOT NULL",
            params![share_id],
        )?,
        (
            FileShareWork::Revoke {
                client_mutation_id, ..
            },
            Some(next),
        ) => connection.execute(
            "UPDATE share_link_revocations SET retry_count = retry_count + 1, next_retry_after_unix_ms = ?2
             WHERE client_mutation_id = ?1",
            params![client_mutation_id, next],
        )?,
        (
            FileShareWork::Revoke {
                client_mutation_id, ..
            },
            None,
        ) => {
            connection.execute(
                "DELETE FROM made_share_links WHERE share_id IN (
                   SELECT share_id FROM share_link_revocations WHERE client_mutation_id = ?1)
                 OR file_id IN (
                   SELECT file_id FROM share_link_revocations WHERE client_mutation_id = ?1)",
                params![client_mutation_id],
            )?;
            connection.execute(
                "DELETE FROM share_link_revocations WHERE client_mutation_id = ?1",
                params![client_mutation_id],
            )?
        }
    };
    Ok(())
}
