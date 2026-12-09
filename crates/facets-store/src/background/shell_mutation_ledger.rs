use crate::files::manifest_sql::u64_from_row;
use crate::{
    to_i64, validate_required, NewShellMutationLedgerEntry, ShellMutationRequest, StoreError,
    StoredShellMutationLedgerEntry,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

pub(crate) fn validate_shell_mutation_entry(
    entry: &NewShellMutationLedgerEntry,
) -> Result<(), StoreError> {
    validate_shell_mutation_request(&entry.request)?;
    validate_required(
        crate::StoreValidationField::ResponseEnvelopeJson,
        &entry.response_envelope_json,
    )?;
    if entry.shell_state_generation == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::BackgroundShellMutationLedgerValidateShellMutationEntryCheckEntryShellStateGeneration, prior_cause: None });
    }
    serde_json::from_str::<serde_json::Value>(&entry.response_envelope_json).map_err(|_| {
        StoreError::Serialization(
            crate::StoreSerializationFailure::InvalidShellMutationEnvelopeJson,
        )
    })?;
    Ok(())
}

fn validate_shell_mutation_request(request: &ShellMutationRequest) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::ScopeId, request.scope.as_str())?;
    validate_required(
        crate::StoreValidationField::MutationKind,
        &request.mutation_kind,
    )
}

pub(crate) fn insert_shell_mutation_ledger_entry_in_transaction(
    transaction: &Transaction<'_>,
    entry: &NewShellMutationLedgerEntry,
) -> Result<StoredShellMutationLedgerEntry, StoreError> {
    validate_shell_mutation_entry(entry)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::BackgroundShellMutationLedgerInsertShellMutationLedgerEntryInTransactionCheckClock, prior_cause: None })?;
    let request = &entry.request;
    transaction.execute(
        r#"
        INSERT INTO shell_mutation_ledger
          (scope_id, client_mutation_id, mutation_kind, request_sha256,
           shell_state_generation, response_envelope_json, committed_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
        params![
            request.scope.as_str(),
            request.client_mutation_id.as_str(),
            &request.mutation_kind,
            request.request_sha256(),
            to_i64(entry.shell_state_generation, crate::StoreNumericField::BackgroundShellMutationLedgerInsertShellMutationLedgerEntryInTransactionWriteEntryShellStateGeneration)?,
            &entry.response_envelope_json,
            to_i64(now, crate::StoreNumericField::BackgroundShellMutationLedgerInsertShellMutationLedgerEntryInTransactionWriteNow)?,
        ],
    )?;

    Ok(StoredShellMutationLedgerEntry {
        client_mutation_id: request.client_mutation_id.as_str().to_owned(),
        mutation_kind: request.mutation_kind.clone(),
        shell_state_generation: entry.shell_state_generation,
        response_envelope_json: entry.response_envelope_json.clone(),
        committed_at_unix_ms: now,
    })
}

pub(crate) fn load_shell_mutation_replay(
    connection: &Connection,
    request: &ShellMutationRequest,
) -> Result<Option<StoredShellMutationLedgerEntry>, StoreError> {
    validate_shell_mutation_request(request)?;
    let Some((stored, stored_request_sha256)) = connection
        .query_row(
            r#"
            SELECT client_mutation_id, mutation_kind, request_sha256,
                   shell_state_generation, response_envelope_json, committed_at_unix_ms
            FROM shell_mutation_ledger
            WHERE scope_id = ?1 AND client_mutation_id = ?2
            "#,
            params![request.scope.as_str(), request.client_mutation_id.as_str()],
            |row| {
                Ok((
                    StoredShellMutationLedgerEntry {
                        client_mutation_id: row.get("client_mutation_id")?,
                        mutation_kind: row.get("mutation_kind")?,
                        shell_state_generation: u64_from_row(row.get("shell_state_generation")?)?,
                        response_envelope_json: row.get("response_envelope_json")?,
                        committed_at_unix_ms: u64_from_row(row.get("committed_at_unix_ms")?)?,
                    },
                    row.get::<_, String>("request_sha256")?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    if stored.mutation_kind != request.mutation_kind
        || stored_request_sha256 != request.request_sha256()
    {
        return Err(StoreError::ClientMutationConflict);
    }
    Ok(Some(stored))
}
