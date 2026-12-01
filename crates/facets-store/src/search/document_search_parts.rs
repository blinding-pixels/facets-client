use std::collections::HashMap;
use std::ops::Range;

use rusqlite::{params, Connection, Transaction};

use crate::{from_i64, to_i64, StoreError};

use super::{validate_document_plaintext_row, DocumentPlaintextRow};

const PART_SEPARATOR: &str = "\n\n";
const MIN_PART_BYTES: usize = 4 * 1024;
const MAX_PART_BYTES: usize = 32 * 1024;
const PART_BOUNDARY_ONE_IN: u64 = 16;
const BATCH_TEXT_BYTES: usize = 32 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct PreparedDocumentSearchRow {
    row: DocumentPlaintextRow,
    parts: Vec<PreparedDocumentSearchPart>,
}

#[derive(Clone, PartialEq, Eq)]
struct PreparedDocumentSearchPart {
    digest: String,
    body: Range<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentSearchPartBatch {
    delete_part_ids: Vec<i64>,
    insert_parts: Vec<usize>,
    reorder_parts: Vec<(i64, u64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentSearchPartPlan {
    pub batches: Vec<DocumentSearchPartBatch>,
    pub unchanged_parts: u64,
}

impl PreparedDocumentSearchRow {
    pub fn new(row: DocumentPlaintextRow) -> Result<Self, StoreError> {
        validate_document_plaintext_row(&row)?;
        let parts = document_search_body_parts(&row.body)
            .into_iter()
            .map(|body| PreparedDocumentSearchPart {
                digest: facets_crypto::document_search_part_sha256_hex(
                    row.body[body.clone()].as_bytes(),
                ),
                body,
            })
            .collect();
        Ok(Self { row, parts })
    }

    pub fn row(&self) -> &DocumentPlaintextRow {
        &self.row
    }

    fn part_body(&self, index: usize) -> Result<&str, StoreError> {
        let part = self.parts.get(index).ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SearchDocumentSearchPartsPartBodyCheckRange,
            prior_cause: None,
        })?;
        Ok(&self.row.body[part.body.clone()])
    }
}

impl DocumentSearchPartBatch {
    pub fn parts_written(&self) -> u64 {
        (self.delete_part_ids.len() + self.insert_parts.len()) as u64
    }
}

fn document_search_body_parts(body: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    if body.is_empty() {
        return parts;
    }
    let mut part_start = 0;
    let mut segment_start = 0;
    loop {
        let Some(separator) = body[segment_start..].find(PART_SEPARATOR) else {
            parts.push(part_start..body.len());
            return parts;
        };
        let separator = segment_start + separator;
        let part_bytes = separator - part_start;
        let segment = &body[segment_start..separator];
        if part_bytes >= MAX_PART_BYTES
            || (part_bytes >= MIN_PART_BYTES
                && segment_boundary_hash(segment).is_multiple_of(PART_BOUNDARY_ONE_IN))
        {
            parts.push(part_start..separator);
            part_start = separator + PART_SEPARATOR.len();
        }
        segment_start = separator + PART_SEPARATOR.len();
    }
}

fn segment_boundary_hash(segment: &str) -> u64 {
    segment.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub(crate) fn plan_document_search_parts(
    connection: &Connection,
    prepared: &PreparedDocumentSearchRow,
) -> Result<DocumentSearchPartPlan, StoreError> {
    let row = &prepared.row;
    let mut statement = connection.prepare_cached(
        "SELECT id, part_digest, part_order, body_bytes
         FROM document_plaintext_search_parts
         WHERE search_row_id = ?1
         ORDER BY part_order ASC, id ASC",
    )?;
    let mut existing: HashMap<String, Vec<(i64, u64, usize)>> = HashMap::new();
    let mut rows = statement.query(params![&row.search_row_id])?;
    while let Some(stored) = rows.next()? {
        existing.entry(stored.get(1)?).or_default().push((
            stored.get(0)?,
            from_i64(stored.get(2)?, crate::StoreNumericField::SearchDocumentSearchPartsPlanDocumentSearchPartsReadColumn2)?,
            usize::try_from(stored.get::<_, i64>(3)?).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SearchDocumentSearchPartsPlanDocumentSearchPartsCheckStoredGet, prior_cause: None })?,
        ));
    }
    for parts in existing.values_mut() {
        parts.reverse();
    }

    let mut plan = DocumentSearchPartPlan::default();
    let mut current = DocumentSearchPartBatch::default();
    let mut current_bytes = 0;
    let mut reorders = Vec::new();
    for (index, part) in prepared.parts.iter().enumerate() {
        let order = index as u64;
        if let Some((id, stored_order, _)) = existing.get_mut(&part.digest).and_then(Vec::pop) {
            plan.unchanged_parts += 1;
            if stored_order != order {
                reorders.push((id, order));
            }
            continue;
        }
        start_batch_for(&mut plan, &mut current, &mut current_bytes, part.body.len());
        current.insert_parts.push(index);
    }
    for (id, _, bytes) in existing.into_values().flatten() {
        start_batch_for(&mut plan, &mut current, &mut current_bytes, bytes);
        current.delete_part_ids.push(id);
    }
    current.reorder_parts = reorders;
    if current != DocumentSearchPartBatch::default() {
        plan.batches.push(current);
    }
    Ok(plan)
}

pub(crate) fn apply_document_search_part_batch(
    connection: &mut Connection,
    prepared: &PreparedDocumentSearchRow,
    batch: &DocumentSearchPartBatch,
) -> Result<(), StoreError> {
    let row = &prepared.row;
    let transaction = connection.transaction()?;
    write_document_search_row(&transaction, row, None)?;
    for id in &batch.delete_part_ids {
        transaction.execute(
            "DELETE FROM document_plaintext_search_parts
             WHERE id = ?1 AND search_row_id = ?2",
            params![id, &row.search_row_id],
        )?;
    }
    for index in &batch.insert_parts {
        transaction.execute(
            "INSERT INTO document_plaintext_search_parts
               (search_row_id, part_digest, part_order, body_bytes, body)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                &row.search_row_id,
                &prepared.parts[*index].digest,
                to_i64(*index as u64, crate::StoreNumericField::SearchDocumentSearchPartsApplyDocumentSearchPartBatchWriteValue)?,
                to_i64(prepared.parts[*index].body.len() as u64, crate::StoreNumericField::SearchDocumentSearchPartsApplyDocumentSearchPartBatchWriteValue2)?,
                prepared.part_body(*index)?
            ],
        )?;
    }
    for (id, order) in &batch.reorder_parts {
        transaction.execute(
            "UPDATE document_plaintext_search_parts SET part_order = ?1
             WHERE id = ?2 AND search_row_id = ?3",
            params![to_i64(*order, crate::StoreNumericField::SearchDocumentSearchPartsApplyDocumentSearchPartBatchWriteOrder)?, id, &row.search_row_id],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn finish_document_search_row(
    connection: &mut Connection,
    prepared: &PreparedDocumentSearchRow,
) -> Result<bool, StoreError> {
    let row = &prepared.row;
    let transaction = connection.transaction()?;
    let stored_digests = {
        let mut statement = transaction.prepare_cached(
            "SELECT part_digest FROM document_plaintext_search_parts
             WHERE search_row_id = ?1
             ORDER BY part_order ASC, id ASC",
        )?;
        let digests = statement
            .query_map(params![&row.search_row_id], |stored| {
                stored.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        digests
    };
    if !stored_digests
        .iter()
        .map(String::as_str)
        .eq(prepared.parts.iter().map(|part| part.digest.as_str()))
    {
        return Ok(false);
    }
    write_document_search_row(&transaction, row, row.document_version.as_deref())?;
    transaction.commit()?;
    Ok(true)
}

fn write_document_search_row(
    transaction: &Transaction<'_>,
    row: &DocumentPlaintextRow,
    document_version: Option<&str>,
) -> Result<(), StoreError> {
    let on_conflict = if document_version.is_some() {
        "DO UPDATE SET
          document_id = excluded.document_id,
          space_id = excluded.space_id,
          source_project_id = excluded.source_project_id,
          title = excluded.title,
          updated_at = excluded.updated_at,
          document_version = excluded.document_version,
          projection_version = excluded.projection_version,
          generation = excluded.generation,
          content_role = excluded.content_role,
          extraction_policy = excluded.extraction_policy"
    } else {
        "DO UPDATE SET document_version = NULL"
    };
    transaction.execute(
        &format!(
            "INSERT INTO document_plaintext_search_rows
               (search_row_id, document_id, space_id, source_project_id, title, updated_at,
                document_version, projection_version, generation, content_role,
                extraction_policy)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(search_row_id) {on_conflict}"
        ),
        params![
            &row.search_row_id,
            &row.document_id,
            row.space_id.as_str(),
            &row.source_project_id,
            &row.title,
            &row.updated_at,
            document_version,
            to_i64(row.projection_version, crate::StoreNumericField::SearchDocumentSearchPartsWriteDocumentSearchRowWriteRowProjectionVersion)?,
            &row.generation,
            &row.content_role,
            &row.extraction_policy,
        ],
    )?;
    Ok(())
}

pub(crate) fn load_document_search_body(
    connection: &Connection,
    search_row_id: &str,
) -> Result<String, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT body FROM document_plaintext_search_parts
         WHERE search_row_id = ?1
         ORDER BY part_order ASC, id ASC",
    )?;
    let parts = statement
        .query_map(params![search_row_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(parts.join(PART_SEPARATOR))
}

fn start_batch_for(
    plan: &mut DocumentSearchPartPlan,
    current: &mut DocumentSearchPartBatch,
    current_bytes: &mut usize,
    bytes: usize,
) {
    if *current_bytes > 0 && *current_bytes + bytes > BATCH_TEXT_BYTES {
        plan.batches.push(std::mem::take(current));
        *current_bytes = 0;
    }
    *current_bytes += bytes;
}

#[cfg(any(test, feature = "test-support"))]
pub fn index_document_plaintext_row_for_test(
    store: &mut (impl super::DocumentSearchStore + ?Sized),
    row: DocumentPlaintextRow,
) -> u64 {
    let prepared = PreparedDocumentSearchRow::new(row).expect("document search row should prepare");
    let plan = store
        .plan_document_search_parts(&prepared)
        .expect("document search parts should plan");
    for batch in &plan.batches {
        store
            .apply_document_search_part_batch(&prepared, batch)
            .expect("document search part batch should apply");
    }
    assert!(
        store
            .finish_document_search_row(&prepared)
            .expect("document search row should finish"),
        "the stored parts must match the prepared row"
    );
    plan.batches
        .iter()
        .map(DocumentSearchPartBatch::parts_written)
        .sum()
}
