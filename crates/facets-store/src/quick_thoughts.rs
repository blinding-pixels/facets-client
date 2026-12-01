use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use crate::{NewShellMutationLedgerEntry, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuickThought {
    pub thought_id: String,
    pub text: String,
    pub created_at: String,
    pub dismissed_at: Option<String>,
}

impl QuickThought {
    pub fn dismissed(mut self, dismissed_at: String) -> Self {
        self.text = String::new();
        self.dismissed_at = Some(dismissed_at);
        self
    }

    pub fn supersedes(&self, known: &Self) -> bool {
        match (&self.dismissed_at, &known.dismissed_at) {
            (Some(_), None) => true,
            (Some(candidate), Some(known)) => candidate < known,
            (None, _) => false,
        }
    }

    fn validate(&self) -> Result<(), StoreError> {
        crate::validate_required(crate::StoreValidationField::ItemId, &self.thought_id)?;
        crate::validate_required(crate::StoreValidationField::CreatedAt, &self.created_at)?;
        match &self.dismissed_at {
            Some(dismissed_at) => {
                crate::validate_required(crate::StoreValidationField::DismissedAt, dismissed_at)
            }
            None => crate::validate_required(crate::StoreValidationField::Text, &self.text),
        }
    }
}

fn quick_thought_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<QuickThought> {
    Ok(QuickThought {
        thought_id: row.get(0)?,
        text: row.get(1)?,
        created_at: row.get(2)?,
        dismissed_at: row.get(3)?,
    })
}

fn load_quick_thought_in_transaction(
    transaction: &Transaction<'_>,
    thought_id: &str,
) -> Result<Option<QuickThought>, StoreError> {
    Ok(transaction
        .query_row(
            "SELECT thought_id, text, created_at, dismissed_at FROM quick_thoughts \
             WHERE thought_id = ?1",
            params![thought_id],
            quick_thought_from_row,
        )
        .optional()?)
}

fn write_quick_thought_in_transaction(
    transaction: &Transaction<'_>,
    thought: &QuickThought,
) -> Result<(), StoreError> {
    thought.validate()?;
    transaction.execute(
        "INSERT INTO quick_thoughts (thought_id, text, created_at, dismissed_at) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(thought_id) DO UPDATE SET text = excluded.text, \
         dismissed_at = excluded.dismissed_at",
        params![
            &thought.thought_id,
            if thought.dismissed_at.is_some() {
                ""
            } else {
                thought.text.as_str()
            },
            &thought.created_at,
            &thought.dismissed_at
        ],
    )?;
    Ok(())
}

pub(crate) fn list_quick_thoughts_from_connection(
    connection: &Connection,
) -> Result<Vec<QuickThought>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT thought_id, text, created_at, dismissed_at FROM quick_thoughts \
         ORDER BY created_at DESC, thought_id ASC",
    )?;
    let thoughts = statement
        .query_map([], quick_thought_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(thoughts)
}

pub(crate) fn capture_quick_thought_with_shell_mutation_to_connection(
    connection: &mut Connection,
    thought: &QuickThought,
    mutation: &NewShellMutationLedgerEntry,
) -> Result<(), StoreError> {
    let transaction = connection.transaction()?;
    crate::sqlite_stores::device_retirement_store::reject_edit_on_retired_device_in_connection(
        &transaction,
    )?;
    if load_quick_thought_in_transaction(&transaction, &thought.thought_id)?.is_some() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::ThoughtIdAlreadyExists,
        ));
    }
    write_quick_thought_in_transaction(&transaction, thought)?;
    crate::background::insert_shell_mutation_ledger_entry_in_transaction(&transaction, mutation)?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        &transaction,
        facets_crypto::AccountSealedRecordKind::QuickThoughts,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn dismiss_quick_thought_with_shell_mutation_to_connection(
    connection: &mut Connection,
    thought_id: &str,
    dismissed_at: &str,
    mutation: &NewShellMutationLedgerEntry,
) -> Result<(), StoreError> {
    let transaction = connection.transaction()?;
    crate::sqlite_stores::device_retirement_store::reject_edit_on_retired_device_in_connection(
        &transaction,
    )?;
    let Some(thought) = load_quick_thought_in_transaction(&transaction, thought_id)?
        .filter(|thought| thought.dismissed_at.is_none())
    else {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::ShellQuickThoughtNotFound,
        ));
    };
    write_quick_thought_in_transaction(&transaction, &thought.dismissed(dismissed_at.to_string()))?;
    crate::background::insert_shell_mutation_ledger_entry_in_transaction(&transaction, mutation)?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        &transaction,
        facets_crypto::AccountSealedRecordKind::QuickThoughts,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn merge_quick_thoughts_to_connection(
    connection: &mut Connection,
    thoughts: &[QuickThought],
) -> Result<u64, StoreError> {
    let transaction = connection.transaction()?;
    let mut changed = 0_u64;
    for thought in thoughts {
        let known = load_quick_thought_in_transaction(&transaction, &thought.thought_id)?;
        if known
            .as_ref()
            .is_some_and(|known| !thought.supersedes(known))
        {
            continue;
        }
        write_quick_thought_in_transaction(&transaction, thought)?;
        changed += 1;
    }
    transaction.commit()?;
    Ok(changed)
}
