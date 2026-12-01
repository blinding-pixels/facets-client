use crate::{to_i64, validate_file_id, validate_scope_id, StoreError};
use rusqlite::{params, Connection, Transaction};

use super::{
    validate_file_search_row, validate_file_space_rows_alignment,
    validate_search_metadata_alignment, validate_space_operational_search_metadata_alignment,
    FileSearchRow, FileSearchRowCount, SearchIndexRowCount, SearchMetadataRow,
    OPERATIONAL_SEARCH_ENTITY_KINDS,
};

pub(crate) fn upsert_file_search_row(
    connection: &mut Connection,
    row: FileSearchRow,
) -> Result<FileSearchRowCount, StoreError> {
    validate_file_search_row(&row)?;
    let transaction = connection.transaction()?;
    upsert_file_search_row_in_transaction(&transaction, &row)?;
    transaction.commit()?;

    Ok(FileSearchRowCount { rows: 1 })
}

pub(crate) fn replace_file_search_rows(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    rows: Vec<FileSearchRow>,
) -> Result<FileSearchRowCount, StoreError> {
    validate_file_space_rows_alignment(space_id, &rows)?;

    let transaction = connection.transaction()?;
    transaction.execute(
        "DELETE FROM file_search_rows WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    insert_file_rows(&transaction, &rows)?;
    transaction.commit()?;

    Ok(FileSearchRowCount {
        rows: rows.len() as u64,
    })
}

pub(crate) fn replace_file_search_rows_for_file(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    file_id: &str,
    rows: Vec<FileSearchRow>,
) -> Result<FileSearchRowCount, StoreError> {
    validate_file_id(file_id)?;
    validate_file_space_rows_alignment(space_id, &rows)?;
    if rows.iter().any(|row| row.file_id != file_id) {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::FileSearchRowFileMismatch,
        ));
    }

    let transaction = connection.transaction()?;
    transaction.execute(
        "DELETE FROM file_search_rows WHERE space_id = ?1 AND file_id = ?2",
        params![space_id.as_str(), file_id],
    )?;
    insert_file_rows(&transaction, &rows)?;
    transaction.commit()?;

    Ok(FileSearchRowCount {
        rows: rows.len() as u64,
    })
}

pub(crate) fn delete_file_search_rows_for_file_in_transaction(
    transaction: &Transaction<'_>,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    transaction.execute(
        "DELETE FROM file_search_rows WHERE file_id = ?1",
        params![file_id],
    )?;
    Ok(())
}

pub(crate) fn delete_file_search_rows_for_file_scope(
    connection: &mut Connection,
    file_id: &str,
    scope_id: &facets_sync::ScopeId,
) -> Result<FileSearchRowCount, StoreError> {
    validate_file_id(file_id)?;
    validate_scope_id(scope_id)?;

    let transaction = connection.transaction()?;
    let rows = transaction.execute(
        "DELETE FROM file_search_rows WHERE file_id = ?1 AND scope_id = ?2",
        params![file_id, scope_id.as_str()],
    )?;
    transaction.commit()?;

    Ok(FileSearchRowCount { rows: rows as u64 })
}

pub(crate) fn replace_space_operational_search_metadata_rows(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    metadata_rows: Vec<SearchMetadataRow>,
) -> Result<SearchIndexRowCount, StoreError> {
    validate_space_operational_search_metadata_alignment(space_id, &metadata_rows)?;

    let transaction = connection.transaction()?;
    clear_space_operational_search_metadata_rows_in_transaction(&transaction, space_id)?;
    insert_search_metadata_rows(&transaction, &metadata_rows)?;
    transaction.commit()?;

    Ok(SearchIndexRowCount {
        metadata_rows: metadata_rows.len() as u64,
    })
}

pub(crate) fn replace_search_metadata_rows(
    connection: &mut Connection,
    metadata_rows: Vec<SearchMetadataRow>,
) -> Result<SearchIndexRowCount, StoreError> {
    validate_search_metadata_alignment(&metadata_rows)?;

    let transaction = connection.transaction()?;
    clear_read_model_search_metadata_rows_in_transaction(&transaction)?;
    insert_search_metadata_rows(&transaction, &metadata_rows)?;
    transaction.commit()?;

    Ok(SearchIndexRowCount {
        metadata_rows: metadata_rows.len() as u64,
    })
}

pub(crate) fn delete_search_rows_for_space_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM document_plaintext_search_rows WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_search_rows WHERE space_id = ?1 OR scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM search_metadata_rows WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn insert_file_rows(
    transaction: &Transaction<'_>,
    rows: &[FileSearchRow],
) -> Result<(), StoreError> {
    for row in rows {
        transaction.execute(
            r#"
            INSERT INTO file_search_rows
              (search_row_id, file_id, scope_id, space_id, source_project_id, title, body,
               updated_at, projection_version, generation)
            VALUES
              (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                &row.search_row_id,
                &row.file_id,
                row.scope_id.as_str(),
                row.space_id.as_str(),
                &row.source_project_id,
                &row.title,
                &row.body,
                &row.updated_at,
                to_i64(
                    row.projection_version,
                    crate::StoreNumericField::SearchWriteInsertFileRowsWriteRowProjectionVersion
                )?,
                &row.generation,
            ],
        )?;
    }
    Ok(())
}

fn clear_read_model_search_metadata_rows_in_transaction(
    transaction: &Transaction<'_>,
) -> Result<(), StoreError> {
    transaction.execute(
        &format!(
            "DELETE FROM search_metadata_rows WHERE entity_kind NOT IN ({})",
            operational_entity_kind_placeholders()
        ),
        rusqlite::params_from_iter(OPERATIONAL_SEARCH_ENTITY_KINDS),
    )?;
    Ok(())
}

fn clear_space_operational_search_metadata_rows_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    transaction.execute(
        &format!(
            "DELETE FROM search_metadata_rows
             WHERE space_id = ?1 AND entity_kind IN ({})",
            operational_entity_kind_placeholders()
        ),
        rusqlite::params_from_iter(
            std::iter::once(space_id.as_str()).chain(OPERATIONAL_SEARCH_ENTITY_KINDS),
        ),
    )?;
    Ok(())
}

pub(crate) fn invalidate_discarded_search_projections_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    document_stream_ids: &[String],
    invalidate_operational: bool,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    for document_stream_id in document_stream_ids {
        transaction.execute(
            "DELETE FROM document_plaintext_search_rows
             WHERE space_id = ?1
               AND document_id IN (
                 SELECT display_id FROM local_surface_bindings
                 WHERE scope_id = ?2 AND stream_id = ?3
               )",
            params![space_id.as_str(), scope_id.as_str(), document_stream_id],
        )?;
    }
    if invalidate_operational {
        transaction.execute(
            &format!(
                "DELETE FROM search_metadata_rows
                 WHERE space_id = ?1 AND entity_kind IN ({})",
                operational_entity_kind_placeholders()
            ),
            rusqlite::params_from_iter(
                std::iter::once(space_id.as_str()).chain(OPERATIONAL_SEARCH_ENTITY_KINDS),
            ),
        )?;
    }
    Ok(())
}

fn operational_entity_kind_placeholders() -> String {
    (0..OPERATIONAL_SEARCH_ENTITY_KINDS.len())
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(", ")
}

fn insert_search_metadata_rows(
    transaction: &Transaction<'_>,
    rows: &[SearchMetadataRow],
) -> Result<(), StoreError> {
    for row in rows {
        transaction.execute(
            r#"
            INSERT INTO search_metadata_rows
              (search_id, entity_kind, entity_id, space_id, source_project_id, title, body,
               updated_at)
            VALUES
              (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                &row.search_id,
                &row.entity_kind,
                &row.entity_id,
                row.space_id.as_deref(),
                &row.source_project_id,
                &row.title,
                &row.body,
                &row.updated_at,
            ],
        )?;
    }
    Ok(())
}

fn upsert_file_search_row_in_transaction(
    transaction: &Transaction<'_>,
    row: &FileSearchRow,
) -> Result<(), StoreError> {
    transaction.execute(
        r#"
        INSERT INTO file_search_rows
          (search_row_id, file_id, scope_id, space_id, source_project_id, title, body,
           updated_at, projection_version, generation)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(search_row_id) DO UPDATE SET
          file_id = excluded.file_id,
          scope_id = excluded.scope_id,
          space_id = excluded.space_id,
          source_project_id = excluded.source_project_id,
          title = excluded.title,
          body = excluded.body,
          updated_at = excluded.updated_at,
          projection_version = excluded.projection_version,
          generation = excluded.generation
        "#,
        params![
            &row.search_row_id,
            &row.file_id,
            row.scope_id.as_str(),
            row.space_id.as_str(),
            &row.source_project_id,
            &row.title,
            &row.body,
            &row.updated_at,
            to_i64(
                row.projection_version,
                crate::StoreNumericField::SearchWriteUpsertFileSearchRowInTransactionWriteRowProjectionVersion
            )?,
            &row.generation,
        ],
    )?;
    Ok(())
}
