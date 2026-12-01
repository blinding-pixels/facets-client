use std::collections::{BTreeMap, BTreeSet};

use yrs::{ClientID, Doc, Map, Out, ReadTxn, Transact};

use super::{collect_ydoc_client_ids, decode_ydoc_update, derived_ydoc_writer_client_id};
use crate::validation::local_native_sync_payload_is_too_large;

pub const OPERATIONAL_META_COLLECTION: &str = "sharedOperationalSurface.meta";
pub const OPERATIONAL_TASK_COLLECTION: &str = "sharedOperationalSurface.tasks";
pub const OPERATIONAL_EVENT_COLLECTION: &str = "sharedOperationalSurface.calendarEvents";
pub const OPERATIONAL_REMINDER_COLLECTION: &str = "sharedOperationalSurface.reminders";
pub(crate) const OPERATIONAL_COLLECTIONS: [&str; 3] = [
    OPERATIONAL_TASK_COLLECTION,
    OPERATIONAL_EVENT_COLLECTION,
    OPERATIONAL_REMINDER_COLLECTION,
];
const SOURCE_PROJECT_ID_FIELD: &str = "sourceProjectId";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoredYdocError {
    UpdateDecode { cause: RestoredYdocDecodeCause },
    UpdateApply,
    OperationalRecordInvalid,
    RemapUpdateTooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoredYdocDecodeCause {
    Merge(crate::StoreYdocReadFailure),
    ApplyHistory(crate::StoreError),
    WriterIdentityHistory(crate::StoreError),
}

pub fn validate_restored_ydoc_history(updates: &[Vec<u8>]) -> Result<(), RestoredYdocError> {
    apply_ydoc_updates(&Doc::new(), updates)
}

pub fn operational_project_remap_updates(
    updates: &[Vec<u8>],
    project_ids: &BTreeMap<String, String>,
) -> Result<Vec<Vec<u8>>, RestoredYdocError> {
    let doc = Doc::with_client_id(operational_restore_client_id(updates, project_ids)?.get());
    apply_ydoc_updates(&doc, updates)?;
    let mut replacements = BTreeMap::new();
    {
        let transaction = doc.transact();
        for (collection_index, collection_name) in OPERATIONAL_COLLECTIONS.iter().enumerate() {
            let Some(collection) = transaction.get_map(*collection_name) else {
                continue;
            };
            for (record_key, value) in collection.iter(&transaction) {
                let Out::YMap(record) = value else {
                    return Err(RestoredYdocError::OperationalRecordInvalid);
                };
                let Some(source_project_id) = record.get(&transaction, SOURCE_PROJECT_ID_FIELD)
                else {
                    return Err(RestoredYdocError::OperationalRecordInvalid);
                };
                match source_project_id {
                    Out::Any(yrs::Any::Null) => {}
                    Out::Any(yrs::Any::String(source_project_id)) => {
                        let target_project_id = project_ids
                            .get(source_project_id.as_ref())
                            .map(|id| yrs::Any::String(id.clone().into()))
                            .unwrap_or(yrs::Any::Null);
                        if target_project_id == yrs::Any::String(source_project_id.clone()) {
                            continue;
                        }
                        replacements.insert(
                            (collection_index, record_key.to_string()),
                            (record, target_project_id),
                        );
                    }
                    _ => return Err(RestoredYdocError::OperationalRecordInvalid),
                }
            }
        }
    }
    let mut remaps = Vec::new();
    let mut batch = Vec::new();
    let mut batch_bytes = 0_usize;
    for (record, target_project_id) in replacements.into_values() {
        let record_update = {
            let mut transaction = doc.transact_mut();
            record.insert(&mut transaction, SOURCE_PROJECT_ID_FIELD, target_project_id);
            transaction.encode_update_v1()
        };
        if batch_bytes + record_update.len() > facets_sync::MAX_MLS_APPLICATION_PAYLOAD_BYTES
            && !batch.is_empty()
        {
            remaps.push(merge_remap_batch(&batch)?);
            batch.clear();
            batch_bytes = 0;
        }
        batch_bytes += record_update.len();
        batch.push(record_update);
    }
    if !batch.is_empty() {
        remaps.push(merge_remap_batch(&batch)?);
    }
    Ok(remaps)
}

fn merge_remap_batch(batch: &[Vec<u8>]) -> Result<Vec<u8>, RestoredYdocError> {
    let merged = yrs::merge_updates_v1(batch).map_err(|error| RestoredYdocError::UpdateDecode {
        cause: RestoredYdocDecodeCause::Merge(crate::StoreYdocReadFailure::from_read_error(&error)),
    })?;
    if local_native_sync_payload_is_too_large(&merged) {
        return Err(RestoredYdocError::RemapUpdateTooLarge);
    }
    Ok(merged)
}

fn apply_ydoc_updates(doc: &Doc, updates: &[Vec<u8>]) -> Result<(), RestoredYdocError> {
    for bytes in updates {
        let update =
            decode_ydoc_update(bytes).map_err(|error| RestoredYdocError::UpdateDecode {
                cause: RestoredYdocDecodeCause::ApplyHistory(error),
            })?;
        doc.transact_mut()
            .apply_update(update)
            .map_err(|yrs::error::UpdateError::InvalidParent(..)| RestoredYdocError::UpdateApply)?;
    }
    Ok(())
}

fn operational_restore_client_id(
    updates: &[Vec<u8>],
    project_ids: &BTreeMap<String, String>,
) -> Result<ClientID, RestoredYdocError> {
    let mut present_clients = BTreeSet::new();
    for bytes in updates {
        let update =
            decode_ydoc_update(bytes).map_err(|error| RestoredYdocError::UpdateDecode {
                cause: RestoredYdocDecodeCause::WriterIdentityHistory(error),
            })?;
        collect_ydoc_client_ids(&update, &mut present_clients);
    }
    Ok(derived_ydoc_writer_client_id(
        updates.iter().map(Vec::as_slice).chain(
            project_ids
                .iter()
                .flat_map(|(source, target)| [source.as_bytes(), target.as_bytes()]),
        ),
        &present_clients,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::{updates::decoder::Decode, Any, MapPrelim, StateVector, Update, WriteTxn};

    #[test]
    fn operational_restore_remap_is_byte_stable_rewrites_every_project_reference() {
        let source = Doc::new();
        {
            let mut transaction = source.transact_mut();
            for (collection_name, item_id, source_project_id) in [
                (OPERATIONAL_COLLECTIONS[0], "task-a", Some("project-old-a")),
                (OPERATIONAL_COLLECTIONS[0], "task-b", Some("project-old-b")),
                (OPERATIONAL_COLLECTIONS[1], "event-a", Some("project-old-b")),
                (OPERATIONAL_COLLECTIONS[2], "reminder-a", None),
            ] {
                let collection = transaction.get_or_insert_map(collection_name);
                let record = collection.insert(&mut transaction, item_id, MapPrelim::default());
                record.insert(
                    &mut transaction,
                    SOURCE_PROJECT_ID_FIELD,
                    source_project_id
                        .map(|value| Any::String(value.into()))
                        .unwrap_or(Any::Null),
                );
                record.insert(
                    &mut transaction,
                    "status",
                    Any::from(std::collections::HashMap::from([
                        ("status".to_string(), Any::from("open")),
                        ("completedAt".to_string(), Any::Null),
                        ("startAt".to_string(), Any::from("2032-06-15T09:00:00.000Z")),
                        ("timezone".to_string(), Any::from("UTC")),
                    ])),
                );
            }
        }
        let source_update = source
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        let mappings = BTreeMap::from([
            ("project-old-a".to_string(), "project-new-a".to_string()),
            ("project-old-b".to_string(), "project-new-b".to_string()),
        ]);

        let remaps =
            operational_project_remap_updates(std::slice::from_ref(&source_update), &mappings)
                .unwrap();
        assert!(!remaps.is_empty());
        for _ in 0..8 {
            assert_eq!(
                operational_project_remap_updates(std::slice::from_ref(&source_update), &mappings)
                    .unwrap(),
                remaps,
                "restore retries must author byte-identical operational updates"
            );
        }
        let remap_writers = crate::ydoc_client_ids_for_test(&remaps);
        assert!(
            remap_writers.len() == 1
                && remap_writers.is_disjoint(&crate::ydoc_client_ids_for_test(
                    std::slice::from_ref(&source_update)
                )),
            "restore authors every remap under one writer id that no client of the restored history holds"
        );
        let decoded = Doc::new();
        for update in std::iter::once(&source_update).chain(&remaps) {
            decoded
                .transact_mut()
                .apply_update(Update::decode_v1(update).unwrap())
                .unwrap();
        }
        let transaction = decoded.transact();
        let observed = [
            (OPERATIONAL_COLLECTIONS[0], "task-a"),
            (OPERATIONAL_COLLECTIONS[0], "task-b"),
            (OPERATIONAL_COLLECTIONS[1], "event-a"),
            (OPERATIONAL_COLLECTIONS[2], "reminder-a"),
        ]
        .iter()
        .map(|(collection_name, item_id)| {
            let Out::YMap(record) = transaction
                .get_map(*collection_name)?
                .get(&transaction, item_id)?
            else {
                return None;
            };
            record.get(&transaction, SOURCE_PROJECT_ID_FIELD)
        })
        .collect::<Option<Vec<_>>>();
        assert_eq!(
            observed,
            Some(vec![
                Out::Any(Any::String("project-new-a".into())),
                Out::Any(Any::String("project-new-b".into())),
                Out::Any(Any::String("project-new-b".into())),
                Out::Any(Any::Null),
            ])
        );
    }
}
