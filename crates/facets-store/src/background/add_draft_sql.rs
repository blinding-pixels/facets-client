use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{params, Connection, OptionalExtension, ToSql};

use crate::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddDraftKind {
    Task,
    Event,
    Reminder,
    Thought,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddDraft {
    pub kind: AddDraftKind,
    pub sentence: String,
}

impl AddDraftKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Reminder => "reminder",
            Self::Thought => "thought",
        }
    }
}

impl FromSql for AddDraftKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        [Self::Task, Self::Event, Self::Reminder, Self::Thought]
            .into_iter()
            .find(|kind| kind.as_str() == text)
            .ok_or(FromSqlError::InvalidType)
    }
}

impl ToSql for AddDraftKind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.as_str()))
    }
}

pub(crate) fn add_draft_from_connection(
    connection: &Connection,
) -> Result<Option<AddDraft>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT kind, sentence FROM add_draft WHERE singleton = 1",
            [],
            |row| {
                Ok(AddDraft {
                    kind: row.get(0)?,
                    sentence: row.get(1)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn save_add_draft_in_connection(
    connection: &Connection,
    draft: Option<&AddDraft>,
) -> Result<(), StoreError> {
    match draft.filter(|draft| !draft.sentence.is_empty()) {
        Some(draft) => connection.execute(
            "INSERT INTO add_draft (singleton, kind, sentence) VALUES (1, ?1, ?2)
             ON CONFLICT (singleton) DO UPDATE SET kind = excluded.kind, sentence = excluded.sentence",
            params![draft.kind, draft.sentence],
        )?,
        None => connection.execute("DELETE FROM add_draft", [])?,
    };
    Ok(())
}
