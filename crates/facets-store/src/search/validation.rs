use crate::validation::validate_required;
use crate::{validate_scope_id, StoreError};

use super::{DocumentPlaintextRow, FileSearchRow, SearchIndexQuery, SearchMetadataRow};

const MAX_SEARCH_QUERY_LIMIT: usize = 100;
pub(crate) const OPERATIONAL_SEARCH_ENTITY_KINDS: [&str; 3] = ["task", "event", "reminder"];

const MAX_SEARCH_CONTEXT_IDENTIFIER_CHARS: usize = 256;

pub(crate) fn is_operational_search_entity_kind(entity_kind: &str) -> bool {
    OPERATIONAL_SEARCH_ENTITY_KINDS.contains(&entity_kind)
}

pub(crate) fn validate_document_plaintext_row(
    row: &DocumentPlaintextRow,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SearchRowId, &row.search_row_id)?;
    validate_required(crate::StoreValidationField::DocumentId, &row.document_id)?;
    validate_required(crate::StoreValidationField::SpaceId, &row.space_id)?;
    validate_required(
        crate::StoreValidationField::SourceProjectId,
        &row.source_project_id,
    )?;
    validate_required(crate::StoreValidationField::Generation, &row.generation)?;
    validate_required(crate::StoreValidationField::ContentRole, &row.content_role)?;
    validate_required(
        crate::StoreValidationField::ExtractionPolicy,
        &row.extraction_policy,
    )?;
    if row.projection_version == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::SearchValidationValidateDocumentPlaintextRowCheckRowProjectionVersion, prior_cause: None });
    }
    Ok(())
}

pub(crate) fn validate_file_search_row(row: &FileSearchRow) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SearchRowId, &row.search_row_id)?;
    validate_required(crate::StoreValidationField::FileId, &row.file_id)?;
    validate_scope_id(&row.scope_id)?;
    validate_required(crate::StoreValidationField::SpaceId, &row.space_id)?;
    validate_required(crate::StoreValidationField::Generation, &row.generation)?;
    if row.projection_version == 0 {
        return Err(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SearchValidationValidateFileSearchRowCheckRowProjectionVersion, prior_cause: None });
    }
    Ok(())
}

pub(crate) fn validate_file_space_rows_alignment(
    space_id: &facets_sync::SpaceId,
    rows: &[FileSearchRow],
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SpaceId, space_id)?;
    for row in rows {
        validate_file_search_row(row)?;
        if row.space_id != *space_id {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::FileSearchRowSpaceMismatch,
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_search_metadata_row(row: &SearchMetadataRow) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SearchId, &row.search_id)?;
    validate_required(crate::StoreValidationField::EntityKind, &row.entity_kind)?;
    validate_required(crate::StoreValidationField::EntityId, &row.entity_id)?;
    if row.title.trim().is_empty() && row.body.trim().is_empty() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::SearchMetadataRowTitleOrBodyIsRequired,
        ));
    }
    Ok(())
}

pub(crate) fn validate_search_metadata_alignment(
    rows: &[SearchMetadataRow],
) -> Result<(), StoreError> {
    for row in rows {
        validate_search_metadata_row(row)?;
        if is_operational_search_entity_kind(&row.entity_kind) {
            return Err(StoreError::Validation(crate::StoreValidationFailure::OperationalSearchRowsAreOwnedByTheSpaceOperationalReindex));
        }
    }
    Ok(())
}

pub(crate) fn validate_space_operational_search_metadata_alignment(
    space_id: &facets_sync::SpaceId,
    rows: &[SearchMetadataRow],
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SpaceId, space_id)?;
    for row in rows {
        validate_search_metadata_row(row)?;
        if row.space_id.as_deref() != Some(space_id) {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::SearchMetadataRowSpaceMismatch,
            ));
        }
        if !is_operational_search_entity_kind(&row.entity_kind) {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::SpaceOperationalSearchRowsMustBeATaskEventOrReminder,
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_search_index_query(query: &SearchIndexQuery) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::Text, &query.text)?;
    if query.limit == 0 {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::SearchQueryLimitIsRequired,
        ));
    }
    if query.limit > MAX_SEARCH_QUERY_LIMIT {
        return Err(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SearchValidationValidateSearchIndexQueryCheckQueryLimit,
            prior_cause: None,
        });
    }
    if let Some(context) = query.context.as_ref() {
        match context.route_kind.as_str() {
            "home" | "space" | "project" => {}
            _ => {
                return Err(StoreError::Validation(
                    crate::StoreValidationFailure::SearchQueryContextRouteKindIsInvalid,
                ))
            }
        }
        validate_optional_identifier(
            crate::StoreValidationField::ContextSpaceId,
            context.space_id.as_deref(),
        )?;
        validate_optional_identifier(
            crate::StoreValidationField::ContextSourceProjectId,
            context.source_project_id.as_deref(),
        )?;
    }
    for space_id in &query.readable_space_ids {
        validate_optional_identifier(
            crate::StoreValidationField::ReadableSpaceIds,
            Some(space_id.as_str()),
        )?;
    }
    Ok(())
}

fn validate_optional_identifier(
    field_name: crate::StoreValidationField,
    value: Option<&str>,
) -> Result<(), StoreError> {
    if let Some(value) = value {
        validate_required(field_name, value)?;
        if value.chars().count() > MAX_SEARCH_CONTEXT_IDENTIFIER_CHARS {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::TooLong(field_name),
            ));
        }
    }
    Ok(())
}
