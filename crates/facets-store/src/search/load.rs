use crate::{from_i64, validate_space_id, StoreError};
use rusqlite::{params, Connection};

use super::{DocumentPlaintextRow, FileSearchRow, StaleDocumentSearchTarget};

pub(crate) fn load_document_plaintext_rows(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<DocumentPlaintextRow>, StoreError> {
    validate_space_id(space_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT search_row_id, document_id, space_id, source_project_id, title, updated_at,
               document_version, projection_version, generation, content_role,
               extraction_policy
        FROM document_plaintext_search_rows
        WHERE space_id = ?1
        ORDER BY search_row_id ASC
        "#,
    )?;

    let mut rows = statement.query(params![space_id.as_str()])?;
    let mut loaded = Vec::new();
    while let Some(row) = rows.next()? {
        loaded.push(DocumentPlaintextRow {
            search_row_id: row.get("search_row_id")?,
            document_id: row.get("document_id")?,
            space_id: row.get::<_, String>("space_id").map(Into::into)?,
            source_project_id: row.get("source_project_id")?,
            title: row.get("title")?,
            body: String::new(),
            updated_at: row.get("updated_at")?,
            document_version: row.get("document_version")?,
            projection_version: from_i64(
                row.get("projection_version")?,
                crate::StoreNumericField::SearchLoadLoadDocumentPlaintextRowsReadProjectionVersion,
            )?,
            generation: row.get("generation")?,
            content_role: row.get("content_role")?,
            extraction_policy: row.get("extraction_policy")?,
        });
    }

    drop(rows);
    drop(statement);
    for row in &mut loaded {
        row.body = super::load_document_search_body(connection, &row.search_row_id)?;
    }
    Ok(loaded)
}

pub(crate) fn load_file_search_rows(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<FileSearchRow>, StoreError> {
    validate_space_id(space_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT search_row_id, file_id, scope_id, space_id, source_project_id, title, body,
               updated_at, projection_version, generation
        FROM file_search_rows
        WHERE space_id = ?1
        ORDER BY search_row_id ASC
        "#,
    )?;

    let mut rows = statement.query(params![space_id.as_str()])?;
    let mut loaded = Vec::new();
    while let Some(row) = rows.next()? {
        loaded.push(FileSearchRow {
            search_row_id: row.get("search_row_id")?,
            file_id: row.get("file_id")?,
            scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
            space_id: row.get::<_, String>("space_id").map(Into::into)?,
            source_project_id: row.get("source_project_id")?,
            title: row.get("title")?,
            body: row.get("body")?,
            updated_at: row.get("updated_at")?,
            projection_version: from_i64(
                row.get("projection_version")?,
                crate::StoreNumericField::SearchLoadLoadFileSearchRowsReadProjectionVersion,
            )?,
            generation: row.get("generation")?,
        });
    }

    Ok(loaded)
}

pub(crate) fn load_search_space_ids(
    connection: &Connection,
) -> Result<Vec<facets_sync::SpaceId>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT space_id FROM document_plaintext_search_rows
         UNION SELECT space_id FROM file_search_rows
         UNION SELECT space_id FROM search_metadata_rows WHERE space_id IS NOT NULL
         ORDER BY space_id ASC",
    )?;
    let space_ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .map(|space_id| space_id.map(Into::into))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(space_ids)
}

pub(crate) fn load_stale_document_search_targets(
    connection: &Connection,
) -> Result<Vec<StaleDocumentSearchTarget>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT candidate.scope_id, candidate.binding_key, candidate.stream_id,
               candidate.display_id, candidate.updated_at_unix_ms, candidate.head_sequence
        FROM (
          SELECT binding.scope_id, binding.binding_key, binding.stream_id, binding.display_id,
                 binding.updated_at_unix_ms,
                 (SELECT MAX(updates.sequence) FROM opaque_updates AS updates
                  WHERE updates.scope_id = binding.scope_id
                    AND updates.stream_id = binding.stream_id) AS head_sequence
          FROM local_surface_bindings AS binding
          WHERE binding.binding_key LIKE 'project-document:%'
            AND binding.pending_removal_structure_sequence IS NULL
        ) AS candidate
        WHERE candidate.head_sequence IS NOT NULL
          AND NOT EXISTS (
            SELECT 1 FROM document_plaintext_search_rows AS indexed
            WHERE indexed.space_id = candidate.scope_id
              AND indexed.document_id = candidate.display_id
              AND indexed.document_version = CAST(candidate.head_sequence AS TEXT)
          )
        ORDER BY candidate.scope_id ASC, candidate.binding_key ASC
        "#,
    )?;
    let mut rows = statement.query([])?;
    let mut targets = Vec::new();
    while let Some(row) = rows.next()? {
        targets.push(StaleDocumentSearchTarget {
            binding: crate::StoredSurfaceBinding {
                scope_id: row.get::<_, String>(0).map(Into::into)?,
                binding_key: row.get(1)?,
                stream_id: row.get(2)?,
                display_id: row.get(3)?,
                updated_at_unix_ms: from_i64(
                    row.get(4)?,
                    crate::StoreNumericField::SearchLoadLoadStaleDocumentSearchTargetsReadColumn4,
                )?,
            },
            head_sequence: from_i64(
                row.get(5)?,
                crate::StoreNumericField::SearchLoadLoadStaleDocumentSearchTargetsReadColumn5,
            )?,
        });
    }
    Ok(targets)
}
