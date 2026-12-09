use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    from_i64, to_i64, validate_loaded_clerk_jwk_from_history,
    validate_loaded_clerk_key_history_entry, validate_new_clerk_key_history_entry,
    NewClerkKeyHistoryEntry, StoreError, StoredClerkJwkFromHistory, StoredClerkKeyHistoryEntry,
};

pub(crate) fn append_direct_clerk_key_history_entry_to_connection(
    connection: &mut Connection,
    entry: NewClerkKeyHistoryEntry,
) -> Result<StoredClerkKeyHistoryEntry, StoreError> {
    let transaction = connection.transaction()?;
    let stored = append_direct_clerk_key_history_entry_in_transaction(&transaction, entry)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn append_direct_clerk_key_history_entry_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    entry: NewClerkKeyHistoryEntry,
) -> Result<StoredClerkKeyHistoryEntry, StoreError> {
    validate_new_clerk_key_history_entry(&entry)?;
    let stored = if let Some(existing) =
        load_clerk_key_history_entry_by_id(&transaction, &entry.entry_id)?
    {
        if existing.issuer_url != entry.issuer_url
            || existing.jwks_snapshot_bytes != entry.jwks_snapshot_bytes
        {
            return Err(StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::EntryIdConflict,
            });
        }
        existing
    } else if let Some(existing) = load_clerk_key_history_entry_by_issuer_and_hash(
        &transaction,
        &entry.issuer_url,
        &facets_crypto::clerk_jwks_snapshot_sha256_hex(&entry.jwks_snapshot_bytes),
    )? {
        if existing.jwks_snapshot_bytes != entry.jwks_snapshot_bytes {
            return Err(StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::SnapshotHashConflict,
            });
        }
        existing
    } else {
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::TrustClerkKeyHistorySqlAppendDirectClerkKeyHistoryEntryToConnectionCheckClock, prior_cause: None })?;
        let snapshot_sha256 =
            facets_crypto::clerk_jwks_snapshot_sha256_hex(&entry.jwks_snapshot_bytes);
        transaction.execute(
            r#"
            INSERT INTO clerk_key_history_entries
              (entry_id, issuer_url, jwks_snapshot_bytes, jwks_snapshot_sha256,
               captured_at_unix_ms, created_at_unix_ms)
            VALUES
              (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                &entry.entry_id,
                &entry.issuer_url,
                &entry.jwks_snapshot_bytes,
                &snapshot_sha256,
                to_i64(entry.captured_at_unix_ms, crate::StoreNumericField::TrustClerkKeyHistorySqlAppendDirectClerkKeyHistoryEntryToConnectionWriteEntryCapturedAtUnixMs)?,
                to_i64(now, crate::StoreNumericField::TrustClerkKeyHistorySqlAppendDirectClerkKeyHistoryEntryToConnectionWriteNow)?,
            ],
        )?;
        load_clerk_key_history_entry_by_id(&transaction, &entry.entry_id)?.ok_or(
            StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::InsertedEntryMissing,
            },
        )?
    };
    mark_clerk_key_history_entry_directly_trusted(
        transaction,
        &stored,
        &entry.directly_fetched_jwks_snapshot_bytes,
    )?;
    Ok(stored)
}

pub(crate) fn load_directly_trusted_clerk_key_history_from_connection(
    connection: &Connection,
    limit: usize,
) -> Result<Vec<NewClerkKeyHistoryEntry>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT history.entry_id, history.issuer_url, history.jwks_snapshot_bytes,
               history.captured_at_unix_ms, trust.directly_fetched_jwk_json
        FROM clerk_key_history_entries AS history
        INNER JOIN direct_clerk_jwk_trust AS trust
          ON trust.key_history_entry_id = history.entry_id
         AND trust.issuer_url = history.issuer_url
         AND trust.jwks_snapshot_sha256 = history.jwks_snapshot_sha256
        ORDER BY history.captured_at_unix_ms DESC, history.entry_id ASC, trust.kid ASC
        "#,
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Vec<u8>>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, Vec<u8>>(4)?,
        ))
    })?;
    let mut entries = Vec::<(NewClerkKeyHistoryEntry, Vec<serde_json::Value>)>::new();
    for row in rows {
        let (entry_id, issuer_url, jwks_snapshot_bytes, captured_at, jwk_json) = row?;
        let jwk = serde_json::from_slice(&jwk_json).map_err(|error| {
            StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::EntryJsonDecode(error.classify()),
            }
        })?;
        let held = entries.len();
        match entries.last_mut().filter(|(last, _)| last.entry_id == entry_id) {
            Some((_, keys)) => keys.push(jwk),
            None if held == limit => break,
            None => entries.push((
                NewClerkKeyHistoryEntry {
                    entry_id,
                    issuer_url,
                    jwks_snapshot_bytes,
                    directly_fetched_jwks_snapshot_bytes: Vec::new(),
                    captured_at_unix_ms: from_i64(
                        captured_at,
                        crate::StoreNumericField::TrustClerkKeyHistorySqlLoadDirectlyTrustedClerkKeyHistoryFromConnectionReadCapturedAt,
                    )?,
                },
                vec![jwk],
            )),
        }
    }
    entries
        .into_iter()
        .map(|(mut entry, keys)| {
            entry.directly_fetched_jwks_snapshot_bytes =
                serde_json::to_vec(&serde_json::json!({ "keys": keys })).map_err(|error| {
                    StoreError::InvalidClerkKeyHistoryState {
                        cause: crate::StoreClerkKeyHistoryCause::SnapshotKeyEncode(
                            error.classify(),
                        ),
                    }
                })?;
            Ok(entry)
        })
        .collect()
}

fn mark_clerk_key_history_entry_directly_trusted(
    connection: &Connection,
    entry: &StoredClerkKeyHistoryEntry,
    directly_fetched_jwks_snapshot_bytes: &[u8],
) -> Result<(), StoreError> {
    let directly_fetched_keys = extract_all_jwks(directly_fetched_jwks_snapshot_bytes)?;
    if directly_fetched_keys.is_empty() {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::DirectTrustKeysEmpty,
        });
    }
    let trusted_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustClerkKeyHistorySqlMarkClerkKeyHistoryEntryDirectlyTrustedCheckClock, prior_cause: None })?;
    for (kid, directly_fetched_jwk_json) in directly_fetched_keys {
        connection.execute(
            r#"
            INSERT OR IGNORE INTO direct_clerk_jwk_trust
              (key_history_entry_id, issuer_url, jwks_snapshot_sha256, kid,
               directly_fetched_jwk_json, trusted_at_unix_ms)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                &entry.entry_id,
                &entry.issuer_url,
                &entry.jwks_snapshot_sha256,
                &kid,
                &directly_fetched_jwk_json,
                to_i64(trusted_at_unix_ms, crate::StoreNumericField::TrustClerkKeyHistorySqlMarkClerkKeyHistoryEntryDirectlyTrustedWriteTrustedAtUnixMs)?,
            ],
        )?;
        let marker = connection
            .query_row(
                r#"
                SELECT issuer_url, jwks_snapshot_sha256, directly_fetched_jwk_json
                FROM direct_clerk_jwk_trust
                WHERE key_history_entry_id = ?1 AND kid = ?2
                LIMIT 1
                "#,
                params![&entry.entry_id, &kid],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Vec<u8>>(2)?,
                    ))
                },
            )
            .optional()?;
        if marker.as_ref()
            != Some(&(
                entry.issuer_url.clone(),
                entry.jwks_snapshot_sha256.clone(),
                directly_fetched_jwk_json,
            ))
        {
            return Err(StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::DirectTrustMarkerMismatch,
            });
        }
    }
    Ok(())
}

fn load_clerk_key_history_entry_by_issuer_and_hash(
    connection: &Connection,
    issuer_url: &str,
    jwks_snapshot_sha256: &str,
) -> Result<Option<StoredClerkKeyHistoryEntry>, StoreError> {
    if required_text_is_invalid(issuer_url) {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::IssuerInvalid,
        });
    }
    crate::validate_sha256_hex(jwks_snapshot_sha256)?;
    let raw = connection
        .query_row(
            r#"
            SELECT entry_id, issuer_url, jwks_snapshot_bytes, jwks_snapshot_sha256,
                   captured_at_unix_ms, created_at_unix_ms
            FROM clerk_key_history_entries
            WHERE issuer_url = ?1 AND jwks_snapshot_sha256 = ?2
            LIMIT 1
            "#,
            params![issuer_url, jwks_snapshot_sha256],
            clerk_key_history_entry_from_row,
        )
        .optional()?;
    raw.map(validate_loaded_clerk_key_history_entry).transpose()
}

pub(crate) fn lookup_clerk_jwks_by_issuer_and_kid_from_connection(
    connection: &Connection,
    issuer_url: &str,
    kid: &str,
) -> Result<Vec<StoredClerkJwkFromHistory>, StoreError> {
    validate_issuer_and_kid(issuer_url, kid)?;
    let mut statement = connection.prepare(
        r#"
        SELECT history.entry_id, history.issuer_url, trust.kid,
               history.jwks_snapshot_sha256, trust.directly_fetched_jwk_json,
               history.captured_at_unix_ms
        FROM clerk_key_history_entries AS history
        INNER JOIN direct_clerk_jwk_trust AS trust
          ON trust.key_history_entry_id = history.entry_id
         AND trust.issuer_url = history.issuer_url
         AND trust.jwks_snapshot_sha256 = history.jwks_snapshot_sha256
        WHERE history.issuer_url = ?1 AND trust.kid = ?2
        ORDER BY history.captured_at_unix_ms ASC, history.entry_id ASC
        "#,
    )?;
    let rows = statement.query_map(params![issuer_url, kid], |row| {
        Ok(StoredClerkJwkFromHistory {
            key_history_entry_id: row.get(0)?,
            issuer_url: row.get(1)?,
            kid: row.get(2)?,
            jwks_snapshot_sha256: row.get(3)?,
            jwk_json: row.get(4)?,
            captured_at_unix_ms: from_i64(
                row.get::<_, i64>(5)?,
                crate::StoreNumericField::TrustClerkKeyHistorySqlLookupClerkJwksByIssuerAndKidFromConnectionReadColumn5,
            )
            .map_err(rusqlite::Error::from)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(validate_loaded_clerk_jwk_from_history)
        .collect()
}

pub(crate) fn verify_clerk_jwks_snapshot_sha256_from_connection(
    connection: &Connection,
    entry_id: &str,
    presented_jwks_snapshot_sha256: &str,
) -> Result<bool, StoreError> {
    if required_text_is_invalid(entry_id)
        || required_text_is_invalid(presented_jwks_snapshot_sha256)
    {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::PresentedSnapshotBindingInvalid,
        });
    }
    crate::validate_sha256_hex(presented_jwks_snapshot_sha256)?;
    Ok(connection
        .query_row(
            r#"
            SELECT 1
            FROM clerk_key_history_entries AS history
            INNER JOIN direct_clerk_jwk_trust AS trust
              ON trust.key_history_entry_id = history.entry_id
             AND trust.issuer_url = history.issuer_url
             AND trust.jwks_snapshot_sha256 = history.jwks_snapshot_sha256
            WHERE history.entry_id = ?1
              AND history.jwks_snapshot_sha256 = ?2
            LIMIT 1
            "#,
            params![entry_id, presented_jwks_snapshot_sha256],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn load_clerk_key_history_entry_by_id(
    connection: &Connection,
    entry_id: &str,
) -> Result<Option<StoredClerkKeyHistoryEntry>, StoreError> {
    if required_text_is_invalid(entry_id) {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::LookupEntryIdInvalid,
        });
    }
    let raw = connection
        .query_row(
            r#"
            SELECT entry_id, issuer_url, jwks_snapshot_bytes, jwks_snapshot_sha256,
                   captured_at_unix_ms, created_at_unix_ms
            FROM clerk_key_history_entries
            WHERE entry_id = ?1
            LIMIT 1
            "#,
            params![entry_id],
            clerk_key_history_entry_from_row,
        )
        .optional()?;
    raw.map(validate_loaded_clerk_key_history_entry).transpose()
}

fn clerk_key_history_entry_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredClerkKeyHistoryEntry> {
    Ok(StoredClerkKeyHistoryEntry {
        entry_id: row.get(0)?,
        issuer_url: row.get(1)?,
        jwks_snapshot_bytes: row.get(2)?,
        jwks_snapshot_sha256: row.get(3)?,
        captured_at_unix_ms: from_i64(
            row.get::<_, i64>(4)?,
            crate::StoreNumericField::TrustClerkKeyHistorySqlClerkKeyHistoryEntryFromRowReadColumn4,
        )
        .map_err(rusqlite::Error::from)?,
        created_at_unix_ms: from_i64(
            row.get::<_, i64>(5)?,
            crate::StoreNumericField::TrustClerkKeyHistorySqlClerkKeyHistoryEntryFromRowReadColumn5,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn extract_all_jwks(jwks_snapshot_bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
    let snapshot: serde_json::Value =
        serde_json::from_slice(jwks_snapshot_bytes).map_err(|error| {
            StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::SnapshotJsonDecode(error.classify()),
            }
        })?;
    let keys = snapshot
        .get("keys")
        .and_then(serde_json::Value::as_array)
        .filter(|keys| !keys.is_empty())
        .ok_or(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::SnapshotKeysMissing,
        })?;
    let mut extracted = Vec::with_capacity(keys.len());
    for key in keys {
        let kid = key
            .get("kid")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|kid| !kid.is_empty())
            .ok_or(StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::SnapshotKeyIdMissing,
            })?;
        if extracted.iter().any(|(seen_kid, _)| seen_kid == kid) {
            return Err(StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::SnapshotDuplicateKeyId,
            });
        }
        let jwk_json =
            serde_json::to_vec(key).map_err(|error| StoreError::InvalidClerkKeyHistoryState {
                cause: crate::StoreClerkKeyHistoryCause::SnapshotKeyEncode(error.classify()),
            })?;
        extracted.push((kid.to_string(), jwk_json));
    }
    Ok(extracted)
}

fn validate_issuer_and_kid(issuer_url: &str, kid: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(issuer_url) || required_text_is_invalid(kid) {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::LookupIssuerOrKeyIdInvalid,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_unmarked_jwks_is_ignored_until_direct_clerk_revalidation() {
        let mut store = crate::tests::test_store("clerk-unmarked-jwks");
        let connection = &mut store.connection;
        let legacy_snapshot = serde_json::json!({
            "keys": [{
                "kty": "RSA",
                "use": "sig",
                "alg": "RS256",
                "kid": "relay-poisoned-kid",
                "n": "relay-poisoned-modulus",
                "e": "AQAB"
            }]
        })
        .to_string()
        .into_bytes();
        let directly_fetched_snapshot = serde_json::json!({
            "keys": [{
                "kty": "RSA",
                "use": "sig",
                "alg": "RS256",
                "kid": "direct-clerk-kid",
                "n": "direct-clerk-modulus",
                "e": "AQAB"
            }]
        })
        .to_string()
        .into_bytes();
        let snapshot_sha256 = facets_crypto::clerk_jwks_snapshot_sha256_hex(&legacy_snapshot);
        connection
            .execute(
                r#"
                INSERT INTO clerk_key_history_entries
                  (entry_id, issuer_url, jwks_snapshot_bytes, jwks_snapshot_sha256,
                   captured_at_unix_ms, created_at_unix_ms)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![
                    "legacy-relay-entry",
                    "https://clerk.example",
                    &legacy_snapshot,
                    &snapshot_sha256,
                    100_i64,
                    100_i64,
                ],
            )
            .expect("legacy unmarked history should seed");

        assert!(lookup_clerk_jwks_by_issuer_and_kid_from_connection(
            connection,
            "https://clerk.example",
            "relay-poisoned-kid",
        )
        .expect("unmarked lookup should succeed")
        .is_empty());
        assert!(!verify_clerk_jwks_snapshot_sha256_from_connection(
            connection,
            "legacy-relay-entry",
            &snapshot_sha256,
        )
        .expect("unmarked snapshot verification should succeed closed"));

        append_direct_clerk_key_history_entry_to_connection(
            connection,
            NewClerkKeyHistoryEntry {
                entry_id: "legacy-relay-entry".to_string(),
                issuer_url: "https://clerk.example".to_string(),
                jwks_snapshot_bytes: legacy_snapshot,
                directly_fetched_jwks_snapshot_bytes: directly_fetched_snapshot,
                captured_at_unix_ms: 200,
            },
        )
        .expect("direct Clerk revalidation should trust only the independently fetched key");

        assert!(lookup_clerk_jwks_by_issuer_and_kid_from_connection(
            connection,
            "https://clerk.example",
            "relay-poisoned-kid",
        )
        .expect("relay-poisoned key lookup should succeed closed")
        .is_empty());
        assert_eq!(
            lookup_clerk_jwks_by_issuer_and_kid_from_connection(
                connection,
                "https://clerk.example",
                "direct-clerk-kid",
            )
            .expect("directly trusted lookup should succeed")
            .len(),
            1
        );
        assert!(verify_clerk_jwks_snapshot_sha256_from_connection(
            connection,
            "legacy-relay-entry",
            &snapshot_sha256,
        )
        .expect("directly trusted snapshot should verify"));
    }
}
