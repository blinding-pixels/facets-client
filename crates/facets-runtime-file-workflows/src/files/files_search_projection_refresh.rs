use crate::{FileAuthorityContext, FilesRuntimeError};
use facets_store::{FileSearchRow, StoredFileManifestRow};

use super::FilesRuntime;

impl FilesRuntime {
    #[cfg(feature = "test-support")]
    pub fn test_support_file_search_rows_for_manifest(
        &self,
        manifest: &StoredFileManifestRow,
        context: &FileAuthorityContext,
    ) -> Result<Vec<FileSearchRow>, FilesRuntimeError> {
        self.file_search_rows_for_manifest(manifest, context)
    }

    pub(crate) fn file_search_rows_for_manifest(
        &self,
        manifest: &StoredFileManifestRow,
        context: &FileAuthorityContext,
    ) -> Result<Vec<FileSearchRow>, FilesRuntimeError> {
        let mut next_rows = Vec::new();
        let Some(summary) = self.file_manifest_summary(&manifest.file_id, context)? else {
            return Ok(next_rows);
        };

        if summary.associated_project_ids.is_empty() {
            next_rows.push(FileSearchRow {
                search_row_id: space_file_search_row_id(&summary.space_id, &summary.file_id),
                file_id: summary.file_id.clone(),
                scope_id: manifest.scope_id.clone(),
                space_id: summary.space_id.clone(),
                source_project_id: None,
                title: summary.display_name.clone(),
                body: file_search_body(&summary),
                updated_at: Some(summary.updated_at.clone()),
                projection_version: 1,
                generation: format!("file-search:{}:{}", summary.file_id, summary.revision_id),
            });
        } else {
            for project_id in &summary.associated_project_ids {
                next_rows.push(FileSearchRow {
                    search_row_id: format!(
                        "file:{}:{}:{}",
                        summary.space_id, project_id, summary.file_id
                    ),
                    file_id: summary.file_id.clone(),
                    scope_id: manifest.scope_id.clone(),
                    space_id: summary.space_id.clone(),
                    source_project_id: Some(project_id.clone()),
                    title: summary.display_name.clone(),
                    body: file_search_body(&summary),
                    updated_at: Some(summary.updated_at.clone()),
                    projection_version: 1,
                    generation: format!("file-search:{}:{}", summary.file_id, summary.revision_id),
                });
            }
        }
        Ok(next_rows)
    }

    pub(crate) fn replace_file_search_rows_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
        next_rows: Vec<FileSearchRow>,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .replace_file_search_rows(space_id, next_rows)
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }

    pub(crate) fn replace_file_search_rows_for_file(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        next_rows: Vec<FileSearchRow>,
    ) -> Result<(), FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .replace_file_search_rows_for_file(space_id, file_id, next_rows)
            .map(|_| ())
            .map_err(FilesRuntimeError::from)
    }
}

pub fn space_file_search_row_id(space_id: &str, file_id: &str) -> String {
    format!("file:{space_id}:space-files:{file_id}")
}

fn file_search_body(summary: &super::FileManifestSummary) -> String {
    let mut parts = Vec::new();
    if let Some(extension) = summary.extension_hint.as_deref() {
        let extension = extension.trim();
        if !extension.is_empty() {
            parts.push(extension.to_ascii_uppercase());
        }
    }
    if let Some(media_type) = summary.declared_media_type.as_deref() {
        let media_type = media_type.trim();
        if !media_type.is_empty() {
            parts.push(media_type.to_string());
        }
    }
    parts.push(format!("{} bytes", summary.plaintext_size_bytes));
    parts.join(" ")
}
