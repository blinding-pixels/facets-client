use crate::validation::required_text_is_invalid;
use crate::StoreError;
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct NewClerkKeyHistoryEntry {
    pub entry_id: String,
    pub issuer_url: String,
    pub jwks_snapshot_bytes: Vec<u8>,
    pub directly_fetched_jwks_snapshot_bytes: Vec<u8>,
    pub captured_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredClerkKeyHistoryEntry {
    pub entry_id: String,
    pub issuer_url: String,
    pub jwks_snapshot_bytes: Vec<u8>,
    pub jwks_snapshot_sha256: String,
    pub captured_at_unix_ms: u64,
    pub created_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredClerkJwkFromHistory {
    pub key_history_entry_id: String,
    pub issuer_url: String,
    pub kid: String,
    pub jwks_snapshot_sha256: String,
    pub jwk_json: Vec<u8>,
    pub captured_at_unix_ms: u64,
}

impl fmt::Debug for NewClerkKeyHistoryEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewClerkKeyHistoryEntry")
            .field("entry_id", &self.entry_id)
            .field("issuer_url", &redact_text(&self.issuer_url))
            .field(
                "jwks_snapshot_bytes",
                &redact_bytes(&self.jwks_snapshot_bytes),
            )
            .field(
                "directly_fetched_jwks_snapshot_bytes",
                &redact_bytes(&self.directly_fetched_jwks_snapshot_bytes),
            )
            .field("captured_at_unix_ms", &self.captured_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredClerkKeyHistoryEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredClerkKeyHistoryEntry")
            .field("entry_id", &self.entry_id)
            .field("issuer_url", &redact_text(&self.issuer_url))
            .field(
                "jwks_snapshot_bytes",
                &redact_bytes(&self.jwks_snapshot_bytes),
            )
            .field("jwks_snapshot_sha256", &self.jwks_snapshot_sha256)
            .field("captured_at_unix_ms", &self.captured_at_unix_ms)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredClerkJwkFromHistory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredClerkJwkFromHistory")
            .field("key_history_entry_id", &self.key_history_entry_id)
            .field("issuer_url", &redact_text(&self.issuer_url))
            .field("kid", &self.kid)
            .field("jwks_snapshot_sha256", &self.jwks_snapshot_sha256)
            .field("jwk_json", &redact_bytes(&self.jwk_json))
            .field("captured_at_unix_ms", &self.captured_at_unix_ms)
            .finish()
    }
}

pub(crate) fn validate_new_clerk_key_history_entry(
    entry: &NewClerkKeyHistoryEntry,
) -> Result<(), StoreError> {
    validate_clerk_key_history_fields(
        &entry.entry_id,
        &entry.issuer_url,
        &entry.jwks_snapshot_bytes,
        entry.captured_at_unix_ms,
    )?;
    if entry.directly_fetched_jwks_snapshot_bytes.is_empty() {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::DirectSnapshotEmpty,
        });
    }
    Ok(())
}

pub(crate) fn validate_loaded_clerk_key_history_entry(
    entry: StoredClerkKeyHistoryEntry,
) -> Result<StoredClerkKeyHistoryEntry, StoreError> {
    validate_clerk_key_history_fields(
        &entry.entry_id,
        &entry.issuer_url,
        &entry.jwks_snapshot_bytes,
        entry.captured_at_unix_ms,
    )?;
    validate_sha256_hex(&entry.jwks_snapshot_sha256)?;
    if entry.created_at_unix_ms == 0 {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::LoadedCreationTimeInvalid,
        });
    }
    Ok(entry)
}

pub(crate) fn validate_loaded_clerk_jwk_from_history(
    jwk: StoredClerkJwkFromHistory,
) -> Result<StoredClerkJwkFromHistory, StoreError> {
    if required_text_is_invalid(&jwk.key_history_entry_id)
        || required_text_is_invalid(&jwk.issuer_url)
        || required_text_is_invalid(&jwk.kid)
        || jwk.jwk_json.is_empty()
        || jwk.captured_at_unix_ms == 0
    {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::LoadedJwkFieldsInvalid,
        });
    }
    validate_sha256_hex(&jwk.jwks_snapshot_sha256)?;
    Ok(jwk)
}

pub(crate) fn validate_sha256_hex(value: &str) -> Result<(), StoreError> {
    use facets_crypto::Sha256HexError::{NotHex, Uppercase, WrongLength};
    let cause = match facets_crypto::Sha256Hex::parse(value) {
        Ok(_) => return Ok(()),
        Err(WrongLength | NotHex) => crate::StoreClerkKeyHistoryCause::DigestShapeInvalid,
        Err(Uppercase) => crate::StoreClerkKeyHistoryCause::DigestUppercase,
    };
    Err(StoreError::InvalidClerkKeyHistoryState { cause })
}

fn validate_clerk_key_history_fields(
    entry_id: &str,
    issuer_url: &str,
    jwks_snapshot_bytes: &[u8],
    captured_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if required_text_is_invalid(entry_id)
        || required_text_is_invalid(issuer_url)
        || jwks_snapshot_bytes.is_empty()
        || captured_at_unix_ms == 0
    {
        return Err(StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::EntryFieldsInvalid,
        });
    }
    serde_json::from_slice::<serde_json::Value>(jwks_snapshot_bytes).map_err(|error| {
        StoreError::InvalidClerkKeyHistoryState {
            cause: crate::StoreClerkKeyHistoryCause::EntryJsonDecode(error.classify()),
        }
    })?;
    Ok(())
}

fn redact_text(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        "<redacted>".to_string()
    }
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{}>", value.len())
}
