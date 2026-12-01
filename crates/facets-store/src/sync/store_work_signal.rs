use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

use rusqlite::{functions::FunctionFlags, Connection};

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StoreWorkChange {
    Lane {
        scope_id: facets_sync::ScopeId,
        stream_id: String,
    },
    AllScopes,
    FileUploads,
    FileDeletes,
    JoinBundleSends,
}

pub type StoreWorkSignal = Arc<dyn Fn(StoreWorkChange) + Send + Sync + 'static>;

#[derive(Clone, Default)]
pub(crate) struct StoreWorkSignalSlot(Arc<Mutex<Option<StoreWorkSignal>>>);

impl StoreWorkSignalSlot {
    pub(crate) fn set(&self, signal: StoreWorkSignal) {
        *self.0.lock().unwrap_or_else(|error| error.into_inner()) = Some(signal);
    }

    fn deliver(&self, changes: BTreeSet<StoreWorkChange>) {
        let signal = self
            .0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(signal) = signal {
            for change in changes {
                signal(change);
            }
        }
    }
}

const STORE_WORK_CHANGED_FUNCTION: &str = "facets_store_work_changed";
const FILE_UPLOADS_SIGNAL: &str = "file-uploads";
const FILE_DELETES_SIGNAL: &str = "file-deletes";
const JOIN_BUNDLE_SENDS_SIGNAL: &str = "join-bundle-sends";

fn work_table_triggers_sql(rule: &crate::sync::WorkDueRule) -> String {
    let signal = match rule.signal {
        crate::sync::WorkSignal::Lane(scope, stream) => {
            format!("SELECT {STORE_WORK_CHANGED_FUNCTION}(NEW.{scope}, NEW.{stream});")
        }
        crate::sync::WorkSignal::AllScopes => {
            format!("SELECT {STORE_WORK_CHANGED_FUNCTION}(NULL, NULL);")
        }
        crate::sync::WorkSignal::FileUploads => {
            format!("SELECT {STORE_WORK_CHANGED_FUNCTION}(NULL, '{FILE_UPLOADS_SIGNAL}');")
        }
        crate::sync::WorkSignal::FileDeletes => {
            format!("SELECT {STORE_WORK_CHANGED_FUNCTION}(NULL, '{FILE_DELETES_SIGNAL}');")
        }
        crate::sync::WorkSignal::JoinBundleSends => {
            format!("SELECT {STORE_WORK_CHANGED_FUNCTION}(NULL, '{JOIN_BUNDLE_SENDS_SIGNAL}');")
        }
    };
    let lease = crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS;
    let new_due = (rule.due_at)("NEW", "0", &lease.to_string());
    let old_due = (rule.due_at)("OLD", "0", &lease.to_string());
    format!(
        "CREATE TEMP TRIGGER IF NOT EXISTS facets_work_{name}_insert
           AFTER INSERT ON main.{table}
           WHEN {new_due} IS NOT NULL
         BEGIN {signal} END;
         CREATE TEMP TRIGGER IF NOT EXISTS facets_work_{name}_update
           AFTER UPDATE ON main.{table}
           WHEN {new_due} IS NOT NULL
            AND (({old_due} IS NULL AND {new_due} <= 0) OR {new_due} < {old_due})
         BEGIN {signal} END;",
        name = rule.name,
        table = rule.table,
    )
}

pub(crate) fn install_store_work_signal(
    connection: &Connection,
    slot: StoreWorkSignalSlot,
) -> Result<(), StoreError> {
    let pending = Arc::new(Mutex::new(BTreeSet::<StoreWorkChange>::new()));
    let recorded = Arc::clone(&pending);
    connection.create_scalar_function(
        STORE_WORK_CHANGED_FUNCTION,
        2,
        FunctionFlags::SQLITE_UTF8,
        move |context| {
            let scope_id = context.get::<Option<String>>(0)?;
            let stream_id = context.get::<Option<String>>(1)?;
            let change = match (scope_id, stream_id) {
                (Some(scope_id), Some(stream_id)) => StoreWorkChange::Lane {
                    scope_id: facets_sync::ScopeId::from(scope_id),
                    stream_id,
                },
                (None, Some(signal)) if signal == FILE_UPLOADS_SIGNAL => {
                    StoreWorkChange::FileUploads
                }
                (None, Some(signal)) if signal == FILE_DELETES_SIGNAL => {
                    StoreWorkChange::FileDeletes
                }
                (None, Some(signal)) if signal == JOIN_BUNDLE_SENDS_SIGNAL => {
                    StoreWorkChange::JoinBundleSends
                }
                (Some(_) | None, Some(_) | None) => StoreWorkChange::AllScopes,
            };
            recorded
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .insert(change);
            Ok(rusqlite::types::Null)
        },
    )?;
    let committed = Arc::clone(&pending);
    connection.commit_hook(Some(move || {
        let changes =
            std::mem::take(&mut *committed.lock().unwrap_or_else(|error| error.into_inner()));
        if !changes.is_empty() {
            slot.deliver(changes);
        }
        false
    }));
    let rolled_back = Arc::clone(&pending);
    connection.rollback_hook(Some(move || {
        rolled_back
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
    }));
    let triggers = crate::sync::WORK_DUE_RULES
        .iter()
        .filter(|rule| rule.wakes_on_write)
        .map(work_table_triggers_sql)
        .collect::<String>();
    connection.execute_batch(&triggers)?;
    Ok(())
}
