use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::authority_sql::{
    load_file_authority_record_from_connection, upsert_file_authority_record_in_transaction,
};
use super::encryption_frame_sql::{
    adopt_staged_file_encryption_frames_in_connection, remove_file_encryption_frames_in_connection,
};
use super::files_metadata::upsert_file_metadata_in_connection;
use crate::{
    from_i64, to_i64, validate_file_content_key, validate_file_folder_node, validate_file_id,
    validate_file_manifest_row, validate_file_project_association, validate_file_upload_job,
    validate_remote_files_index_projection, validate_revision_id, validate_scope_id,
    validate_space_id, validate_stored_file_manifest_row, validate_stored_file_upload_job,
    FilePreviewFacts, FileRevisionRendition, FileUploadJobState, NewFileContentKey,
    NewFileFolderNode, NewFileIngestBundle, NewFileManifestRow, NewFileProjectAssociation,
    NewFileUploadJob, NewRemoteFilesIndexProjection, StoreError, StoredFileFolderNode,
    StoredFileManifestRow, StoredFileProjectAssociation, StoredFileUploadJob,
};

pub(crate) fn remove_file_manifest_projection_for_permanent_delete_in_transaction(
    transaction: &Transaction<'_>,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    transaction.execute(
        "DELETE FROM file_project_associations WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "DELETE FROM file_manifest_rows WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "DELETE FROM file_content_keys
         WHERE file_id = ?1
           AND NOT EXISTS (
             SELECT 1 FROM file_manifest_tombstones
             WHERE file_id = ?1 AND reason = 'user-permanent-delete' AND state = 'delete_pending'
           )",
        params![file_id],
    )?;
    Ok(())
}

pub(crate) fn create_file_ingest_bundle_to_connection(
    connection: &mut Connection,
    bundle: NewFileIngestBundle,
) -> Result<StoredFileManifestRow, StoreError> {
    let file_id = bundle.manifest.file_id.as_str();
    let revision_id = bundle.manifest.revision_id.as_str();
    let scope_id = bundle.manifest.scope_id.as_str();
    if bundle.metadata.file_id != file_id
        || bundle.metadata.revision_id != revision_id
        || bundle.metadata.scope_id != scope_id
        || bundle.content_key.file_id != file_id
        || bundle.content_key.space_id != bundle.manifest.space_id
        || bundle.content_key.revision_id != revision_id
        || bundle.authority.file_id != file_id
        || bundle.authority.revision_id != revision_id
        || bundle.authority.space_id != bundle.manifest.space_id
        || bundle.authority.scope_id != scope_id
        || bundle
            .upload_jobs
            .iter()
            .map(|job| job.rendition)
            .collect::<Vec<_>>()
            != ingest_bundle_renditions(&bundle.manifest)
        || bundle.upload_jobs.iter().any(|job| {
            job.file_id != file_id
                || job.revision_id != revision_id
                || job.scope_id != scope_id
                || job.state != FileUploadJobState::PendingQuotaReservation
        })
        || bundle.metadata.plaintext_size_bytes != Some(bundle.manifest.plaintext_size_bytes)
        || bundle.metadata.materialization_state != crate::FileMaterializationState::NotMaterialized
        || bundle.authority.authority_state != crate::FileAuthorityState::Active
        || bundle
            .project_association
            .as_ref()
            .is_some_and(|association| {
                association.file_id != file_id || association.space_id != bundle.manifest.space_id
            })
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }

    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    crate::reject_space_mutation_for_closure(&transaction, &bundle.manifest.space_id)?;
    crate::reject_local_update_without_publish_authority_in_connection(
        &transaction,
        &facets_sync::ScopeId::from(scope_id),
    )?;
    if load_file_manifest_row_from_connection(&transaction, file_id)?.is_some()
        || super::files_metadata::load_file_metadata_from_connection(&transaction, file_id)?
            .is_some()
        || load_file_authority_record_from_connection(&transaction, file_id)?.is_some()
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::FilesManifestSqlCreateFileIngestBundleToConnectionCheckClock,
        prior_cause: None,
    })?;
    upsert_file_metadata_in_connection(&transaction, bundle.metadata, now_unix_ms)?;
    let mut manifest = upsert_file_manifest_row_in_connection(&transaction, &bundle.manifest)?;
    if let Some(parent_node_id) = bundle.initial_tree_parent_node_id.as_deref() {
        transaction.execute(
            "UPDATE file_manifest_rows SET initial_tree_parent_node_id = ?2 WHERE file_id = ?1",
            params![file_id, parent_node_id],
        )?;
        manifest.initial_tree_parent_node_id = Some(parent_node_id.to_string());
    }
    upsert_file_content_key_in_connection(&transaction, &bundle.content_key, now_unix_ms)?;
    adopt_staged_file_encryption_frames_in_connection(
        &transaction,
        &bundle.encryption_frames_staging_id,
        file_id,
        revision_id,
        &ingest_bundle_renditions(&bundle.manifest),
    )?;
    let space_grant = crate::load_space_grant_record_from_connection(
        &transaction,
        &bundle.authority.vault_id,
        &bundle.authority.scope_id,
        &bundle.authority.stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    upsert_file_authority_record_in_transaction(
        &transaction,
        crate::NewFileAuthorityRecord {
            accepted_epoch: space_grant.accepted_epoch,
            ..bundle.authority
        },
        now_unix_ms,
    )?;
    for job in &bundle.upload_jobs {
        upsert_file_upload_job_in_connection(&transaction, job, now_unix_ms)?;
    }
    if let Some(association) = bundle.project_association.as_ref() {
        upsert_file_project_association_in_connection(&transaction, association, now_unix_ms)?;
    }
    transaction.commit()?;
    Ok(manifest)
}

fn ingest_bundle_renditions(manifest: &NewFileManifestRow) -> Vec<FileRevisionRendition> {
    match manifest.preview {
        Some(_) => vec![
            FileRevisionRendition::Original,
            FileRevisionRendition::Preview,
        ],
        None => vec![FileRevisionRendition::Original],
    }
}

pub(crate) fn create_file_root_folder_node_to_connection(
    connection: &mut Connection,
    node: NewFileFolderNode,
) -> Result<StoredFileFolderNode, StoreError> {
    validate_file_folder_node(&node)?;
    if node.parent_folder_id.is_some() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let transaction = connection.transaction()?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesManifestSqlCreateFileRootFolderNodeToConnectionCheckClock, prior_cause: None })?;
    transaction.execute(
        r#"
        INSERT INTO file_folder_nodes (
          folder_id,
          space_id,
          parent_folder_id,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, NULL, ?3, ?4)
        "#,
        params![
            &node.folder_id,
            node.space_id.as_str(),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlCreateFileRootFolderNodeToConnectionWriteNowUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlCreateFileRootFolderNodeToConnectionWriteNowUnixMsStep2
            )?,
        ],
    )?;
    let stored = load_file_folder_node_from_connection(&transaction, &node.folder_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileRootFolderVanishedAfterInsert,
        )
    })?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_file_root_folder_node_for_space_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredFileFolderNode>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT folder_id
        FROM file_folder_nodes
        WHERE space_id = ?1 AND parent_folder_id IS NULL
        "#,
    )?;
    let mut rows = statement.query(params![space_id.as_str()])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let folder_id: String = row.get(0)?;
    if rows.next()?.is_some() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    load_file_folder_node_from_connection(connection, &folder_id)
}

pub(crate) fn load_file_folder_node_from_connection(
    connection: &Connection,
    folder_id: &str,
) -> Result<Option<StoredFileFolderNode>, StoreError> {
    if required_text_is_invalid(folder_id) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    connection
        .query_row(
            r#"
            SELECT folder_id, space_id, parent_folder_id, created_at_unix_ms, updated_at_unix_ms
            FROM file_folder_nodes
            WHERE folder_id = ?1
            "#,
            params![folder_id],
            |row| {
                Ok(StoredFileFolderNode {
                    folder_id: row.get("folder_id")?,
                    space_id: row.get::<_, String>("space_id").map(Into::into)?,
                    parent_folder_id: row.get("parent_folder_id")?,
                    created_at_unix_ms: u64_from_row(row.get("created_at_unix_ms")?)?,
                    updated_at_unix_ms: u64_from_row(row.get("updated_at_unix_ms")?)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub(crate) fn upsert_file_manifest_row_to_connection(
    connection: &mut Connection,
    row: NewFileManifestRow,
) -> Result<StoredFileManifestRow, StoreError> {
    validate_file_manifest_row(&row)?;

    let transaction = connection.transaction()?;
    let stored = upsert_file_manifest_row_in_connection(&transaction, &row)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_file_manifest_row_in_connection(
    connection: &Connection,
    row: &NewFileManifestRow,
) -> Result<StoredFileManifestRow, StoreError> {
    let parent_folder = load_file_folder_node_from_connection(connection, &row.parent_folder_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
        cause: crate::StoreFileMaterializationCause::Direct,
    })?;
    if parent_folder.space_id != row.space_id || parent_folder.parent_folder_id.is_some() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionCheckClock,
        prior_cause: None,
    })?;
    let created_at_unix_ms = load_file_manifest_row_from_connection(connection, &row.file_id)?
        .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);

    connection.execute(
        r#"
        INSERT INTO file_manifest_rows (
          file_id,
          space_id,
          source_project_id,
          origin_project_id,
          parent_folder_id,
          delete_authority_account_id,
          scope_id,
          revision_id,
          display_name,
          declared_media_type,
          extension_hint,
          plaintext_size_bytes,
          encryption_frame_count,
          manifest_generation,
          key_commitment,
          ciphertext_sha256,
          content_facts_json,
          preview_pixel_width,
          preview_pixel_height,
          preview_plaintext_size_bytes,
          preview_ciphertext_sha256,
          preview_relay_file_id,
          preview_relay_revision_id,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (
          ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19,
          ?20, ?21, ?22, ?23, ?24, ?25
        )
        ON CONFLICT(file_id) DO UPDATE SET
          space_id = excluded.space_id,
          source_project_id = excluded.source_project_id,
          origin_project_id = excluded.origin_project_id,
          parent_folder_id = excluded.parent_folder_id,
          delete_authority_account_id = excluded.delete_authority_account_id,
          scope_id = excluded.scope_id,
          revision_id = excluded.revision_id,
          display_name = excluded.display_name,
          declared_media_type = excluded.declared_media_type,
          extension_hint = excluded.extension_hint,
          plaintext_size_bytes = excluded.plaintext_size_bytes,
          encryption_frame_count = excluded.encryption_frame_count,
          manifest_generation = excluded.manifest_generation,
          key_commitment = excluded.key_commitment,
          ciphertext_sha256 = excluded.ciphertext_sha256,
          content_facts_json = excluded.content_facts_json,
          preview_pixel_width = excluded.preview_pixel_width,
          preview_pixel_height = excluded.preview_pixel_height,
          preview_plaintext_size_bytes = excluded.preview_plaintext_size_bytes,
          preview_ciphertext_sha256 = excluded.preview_ciphertext_sha256,
          preview_relay_file_id = excluded.preview_relay_file_id,
          preview_relay_revision_id = excluded.preview_relay_revision_id,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &row.file_id,
            row.space_id.as_str(),
            &row.source_project_id,
            &row.origin_project_id,
            &row.parent_folder_id,
            &row.delete_authority_account_id,
            row.scope_id.as_str(),
            &row.revision_id,
            &row.display_name,
            &row.declared_media_type,
            &row.extension_hint,
            to_i64(row.plaintext_size_bytes, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteRowPlaintextSizeBytes)?,
            to_i64(row.encryption_frame_count, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteRowEncryptionFrameCount)?,
            to_i64(row.manifest_generation, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteRowManifestGeneration)?,
            &row.key_commitment,
            &row.ciphertext_sha256,
            &row.content_facts_json,
            row.preview.as_ref().map(|preview| preview.pixel_width),
            row.preview.as_ref().map(|preview| preview.pixel_height),
            row.preview
                .as_ref()
                .map(|preview| to_i64(preview.plaintext_size_bytes, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteRowPlaintextSizeBytesStep2))
                .transpose()?,
            row.preview
                .as_ref()
                .map(|preview| &preview.ciphertext_sha256),
            row.preview.as_ref().map(|preview| &preview.relay_file_id),
            row.preview
                .as_ref()
                .map(|preview| &preview.relay_revision_id),
            to_i64(created_at_unix_ms, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesManifestSqlUpsertFileManifestRowInConnectionWriteNowUnixMs)?,
        ],
    )?;

    load_file_manifest_row_from_connection(connection, &row.file_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileManifestVanishedAfterUpsert,
        )
    })
}

pub(crate) fn load_file_manifest_row_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileManifestRow>, StoreError> {
    validate_file_id(file_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT
          file_id,
          space_id,
          source_project_id,
          origin_project_id,
          parent_folder_id,
          delete_authority_account_id,
          scope_id,
          revision_id,
          display_name,
          declared_media_type,
          extension_hint,
          plaintext_size_bytes,
          encryption_frame_count,
          manifest_generation,
          key_commitment,
          ciphertext_sha256,
          content_facts_json,
          preview_pixel_width,
          preview_pixel_height,
          preview_plaintext_size_bytes,
          preview_ciphertext_sha256,
          preview_relay_file_id,
          preview_relay_revision_id,
          preview_relay_object_id,
          revision_object_id,
          initial_tree_parent_node_id,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_manifest_rows
        WHERE file_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    let stored = StoredFileManifestRow {
        file_id: row.get("file_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        source_project_id: row.get("source_project_id")?,
        origin_project_id: row.get("origin_project_id")?,
        parent_folder_id: row.get("parent_folder_id")?,
        delete_authority_account_id: row.get("delete_authority_account_id")?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        revision_id: row.get("revision_id")?,
        display_name: row.get("display_name")?,
        declared_media_type: row.get("declared_media_type")?,
        extension_hint: row.get("extension_hint")?,
        plaintext_size_bytes: from_i64(
            row.get("plaintext_size_bytes")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadPlaintextSizeBytes,
        )?,
        encryption_frame_count: from_i64(
            row.get("encryption_frame_count")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadEncryptionFrameCount,
        )?,
        manifest_generation: from_i64(
            row.get("manifest_generation")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadManifestGeneration,
        )?,
        key_commitment: row.get("key_commitment")?,
        ciphertext_sha256: row.get("ciphertext_sha256")?,
        content_facts_json: row.get("content_facts_json")?,
        preview: match (
            row.get::<_, Option<u32>>("preview_pixel_width")?,
            row.get::<_, Option<u32>>("preview_pixel_height")?,
            row.get::<_, Option<i64>>("preview_plaintext_size_bytes")?,
            row.get::<_, Option<String>>("preview_ciphertext_sha256")?,
            row.get::<_, Option<String>>("preview_relay_file_id")?,
            row.get::<_, Option<String>>("preview_relay_revision_id")?,
        ) {
            (None, None, None, None, None, None) => None,
            (
                Some(pixel_width),
                Some(pixel_height),
                Some(size),
                Some(ciphertext_sha256),
                Some(relay_file_id),
                Some(relay_revision_id),
            ) => Some(FilePreviewFacts {
                pixel_width,
                pixel_height,
                plaintext_size_bytes: from_i64(
                    size,
                    crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadSize,
                )?,
                ciphertext_sha256,
                relay_file_id,
                relay_revision_id,
            }),
            _ => return Err(StoreError::InvalidFileMaterializationState { cause: crate::StoreFileMaterializationCause::Direct }),
        },
        preview_relay_object_id: row.get("preview_relay_object_id")?,
        revision_object_id: row.get("revision_object_id")?,
        initial_tree_parent_node_id: row.get("initial_tree_parent_node_id")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileManifestRowFromConnectionReadUpdatedAtUnixMs,
        )?,
    };
    validate_stored_file_manifest_row(&stored)?;
    Ok(Some(stored))
}

pub(crate) fn bind_file_manifest_revision_object_id_in_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    scope_id: &facets_sync::ScopeId,
    revision_object_id: &str,
) -> Result<StoredFileManifestRow, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    validate_scope_id(scope_id)?;
    facets_crypto::validate_b2_revision_object_id(revision_object_id)
        .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
    let manifest = load_file_manifest_row_from_connection(connection, file_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )?;
    if manifest.revision_id != revision_id
        || manifest.scope_id != *scope_id
        || manifest
            .revision_object_id
            .as_deref()
            .is_some_and(|stored| stored != revision_object_id)
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if manifest.revision_object_id.is_some() {
        return Ok(manifest);
    }
    let updated_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesManifestSqlBindFileManifestRevisionObjectIdInConnectionCheckClock, prior_cause: None })?
        .max(manifest.updated_at_unix_ms.saturating_add(1));
    let updated = connection.execute(
        "UPDATE file_manifest_rows SET revision_object_id = ?1, updated_at_unix_ms = ?2 WHERE file_id = ?3 AND revision_id = ?4 AND scope_id = ?5 AND revision_object_id IS NULL",
        params![revision_object_id, to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesManifestSqlBindFileManifestRevisionObjectIdInConnectionWriteUpdatedAtUnixMs)?, file_id, revision_id, scope_id.as_str()],
    )?;
    if updated != 1 {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    load_file_manifest_row_from_connection(connection, file_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )
}

pub(crate) fn bind_file_manifest_preview_object_id_in_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
    scope_id: &facets_sync::ScopeId,
    preview_relay_object_id: &str,
) -> Result<StoredFileManifestRow, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    validate_scope_id(scope_id)?;
    facets_crypto::validate_b2_revision_object_id(preview_relay_object_id)
        .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
    let manifest = load_file_manifest_row_from_connection(connection, file_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )?;
    if manifest.revision_id != revision_id
        || manifest.scope_id != *scope_id
        || manifest.preview.is_none()
        || manifest
            .preview_relay_object_id
            .as_deref()
            .is_some_and(|stored| stored != preview_relay_object_id)
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if manifest.preview_relay_object_id.is_some() {
        return Ok(manifest);
    }
    let updated_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesManifestSqlBindFileManifestPreviewObjectIdInConnectionCheckClock, prior_cause: None })?
        .max(manifest.updated_at_unix_ms.saturating_add(1));
    let updated = connection.execute(
        "UPDATE file_manifest_rows SET preview_relay_object_id = ?1, updated_at_unix_ms = ?2 WHERE file_id = ?3 AND revision_id = ?4 AND scope_id = ?5 AND preview_relay_object_id IS NULL",
        params![preview_relay_object_id, to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesManifestSqlBindFileManifestPreviewObjectIdInConnectionWriteUpdatedAtUnixMs)?, file_id, revision_id, scope_id.as_str()],
    )?;
    if updated != 1 {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    load_file_manifest_row_from_connection(connection, file_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )
}

pub(crate) fn list_file_manifest_rows_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileManifestRow>, StoreError> {
    super::authority_sql::list_file_records_from_connection(
        connection,
        r#"
        SELECT file_id
        FROM file_manifest_rows
        ORDER BY updated_at_unix_ms DESC, file_id ASC
        "#,
        load_file_manifest_row_from_connection,
        crate::StoreInvariantFailure::ListFileManifestRowsMissing,
    )
}

pub(crate) fn list_space_file_manifest_rows_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredFileManifestRow>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT file_id
        FROM file_manifest_rows
        WHERE space_id = ?1
        ORDER BY updated_at_unix_ms DESC, file_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![space_id.as_str()])?;
    let mut file_ids = Vec::new();
    while let Some(row) = rows.next()? {
        file_ids.push(row.get::<_, String>(0)?);
    }
    file_ids
        .into_iter()
        .map(|file_id| {
            load_file_manifest_row_from_connection(connection, &file_id)?.ok_or({
                StoreError::InvariantViolation(
                    crate::StoreInvariantFailure::ListSpaceFileManifestRowsMissing,
                )
            })
        })
        .collect()
}

pub(crate) fn list_project_file_manifest_rows_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    project_id: &str,
) -> Result<Vec<StoredFileManifestRow>, StoreError> {
    validate_space_id(space_id)?;
    if required_text_is_invalid(project_id) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        r#"
        SELECT manifest.file_id
        FROM file_manifest_rows AS manifest
        JOIN file_project_associations AS association
          ON association.file_id = manifest.file_id
         AND association.space_id = manifest.space_id
        WHERE manifest.space_id = ?1
          AND association.project_id = ?2
        ORDER BY manifest.updated_at_unix_ms DESC, manifest.file_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![space_id.as_str(), project_id])?;
    let mut file_ids = Vec::new();
    while let Some(row) = rows.next()? {
        file_ids.push(row.get::<_, String>(0)?);
    }
    file_ids
        .into_iter()
        .map(|file_id| {
            load_file_manifest_row_from_connection(connection, &file_id)?.ok_or({
                StoreError::InvariantViolation(
                    crate::StoreInvariantFailure::ListProjectFileManifestRowsMissing,
                )
            })
        })
        .collect()
}

pub(crate) fn upsert_file_project_association_to_connection(
    connection: &mut Connection,
    association: NewFileProjectAssociation,
) -> Result<StoredFileProjectAssociation, StoreError> {
    let transaction = connection.transaction()?;
    crate::reject_space_mutation_for_closure(&transaction, &association.space_id)?;
    let stored = upsert_file_project_association_in_connection(
        &transaction,
        &association,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesManifestSqlUpsertFileProjectAssociationToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_file_project_association_in_connection(
    connection: &Connection,
    association: &NewFileProjectAssociation,
    now_unix_ms: u64,
) -> Result<StoredFileProjectAssociation, StoreError> {
    validate_file_project_association(association)?;
    let manifest = load_file_manifest_row_from_connection(connection, &association.file_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    if manifest.space_id != association.space_id {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let created_at_unix_ms = load_file_project_association_from_connection(
        connection,
        &association.file_id,
        &association.project_id,
    )?
    .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);
    connection.execute(
        r#"
        INSERT INTO file_project_associations (
          file_id, space_id, project_id, associated_by, created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(file_id, project_id) DO UPDATE SET
          space_id = excluded.space_id,
          associated_by = excluded.associated_by,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &association.file_id,
            association.space_id.as_str(),
            &association.project_id,
            &association.associated_by,
            to_i64(
                created_at_unix_ms,
                crate::StoreNumericField::FilesManifestSqlUpsertFileProjectAssociationInConnectionWriteCreatedAtUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlUpsertFileProjectAssociationInConnectionWriteNowUnixMs
            )?,
        ],
    )?;
    let stored = load_file_project_association_from_connection(
        connection,
        &association.file_id,
        &association.project_id,
    )?
    .ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileAssociationVanishedAfterUpsert,
        )
    })?;
    Ok(stored)
}

pub(crate) fn remove_file_project_association_from_connection(
    connection: &mut Connection,
    file_id: &str,
    project_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    if required_text_is_invalid(project_id) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let transaction = connection.transaction()?;
    if let Some(manifest) = load_file_manifest_row_from_connection(&transaction, file_id)? {
        crate::reject_space_mutation_for_closure(&transaction, &manifest.space_id)?;
    }
    transaction.execute(
        "DELETE FROM file_project_associations WHERE file_id = ?1 AND project_id = ?2",
        params![file_id, project_id],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn list_file_project_associations_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Vec<StoredFileProjectAssociation>, StoreError> {
    validate_file_id(file_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT file_id, space_id, project_id, associated_by, created_at_unix_ms, updated_at_unix_ms
        FROM file_project_associations
        WHERE file_id = ?1
        ORDER BY project_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let mut associations = Vec::new();
    while let Some(row) = rows.next()? {
        associations.push(StoredFileProjectAssociation {
            file_id: row.get("file_id")?,
            space_id: row.get::<_, String>("space_id").map(Into::into)?,
            project_id: row.get("project_id")?,
            associated_by: row.get("associated_by")?,
            created_at_unix_ms: from_i64(
                row.get("created_at_unix_ms")?,
                crate::StoreNumericField::FilesManifestSqlListFileProjectAssociationsFromConnectionReadCreatedAtUnixMs,
            )?,
            updated_at_unix_ms: from_i64(
                row.get("updated_at_unix_ms")?,
                crate::StoreNumericField::FilesManifestSqlListFileProjectAssociationsFromConnectionReadUpdatedAtUnixMs,
            )?,
        });
    }
    Ok(associations)
}

pub(crate) fn apply_remote_files_index_projection_to_connection(
    connection: &mut Connection,
    projection: NewRemoteFilesIndexProjection,
) -> Result<StoredFileManifestRow, StoreError> {
    validate_remote_files_index_projection(&projection)?;
    let transaction = connection.transaction()?;
    let manifest = apply_remote_files_index_projection_in_connection(&transaction, &projection)?;
    transaction.commit()?;
    Ok(manifest)
}

pub(crate) fn apply_remote_files_index_projection_in_connection(
    connection: &Connection,
    projection: &NewRemoteFilesIndexProjection,
) -> Result<StoredFileManifestRow, StoreError> {
    validate_remote_files_index_projection(projection)?;

    let existing_manifest =
        load_file_manifest_row_from_connection(connection, &projection.manifest.file_id)?;
    if let Some(existing) = existing_manifest.as_ref() {
        if !stored_manifest_immutable_matches_new(existing, &projection.manifest) {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }

    let manifest = match existing_manifest {
        Some(existing) if stored_manifest_matches_new(&existing, &projection.manifest) => existing,
        _ => upsert_file_manifest_row_in_connection(connection, &projection.manifest)?,
    };
    let manifest = match projection.revision_object_id.as_deref() {
        Some(object_id) => bind_file_manifest_revision_object_id_in_connection(
            connection,
            &projection.manifest.file_id,
            &projection.manifest.revision_id,
            &projection.manifest.scope_id,
            object_id,
        )?,
        None if manifest.revision_object_id.is_some() => {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            })
        }
        None => manifest,
    };
    let manifest = match projection.preview_relay_object_id.as_deref() {
        Some(object_id) => bind_file_manifest_preview_object_id_in_connection(
            connection,
            &projection.manifest.file_id,
            &projection.manifest.revision_id,
            &projection.manifest.scope_id,
            object_id,
        )?,
        None => manifest,
    };
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO file_materialization_metadata (
          file_id, revision_id, scope_id, declared_media_type, extension_hint,
          materialization_state, plaintext_size_bytes, materialization_digest_sha256,
          materialized_relative_path, materialization_generation, stale_after_unix_ms,
          revoked_at_unix_ms, created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'not_materialized', ?6, NULL, NULL, 1, NULL, NULL, ?7, ?8)
        ON CONFLICT(file_id) DO NOTHING
        "#,
        params![
            &projection.manifest.file_id,
            &projection.manifest.revision_id,
            projection.manifest.scope_id.as_str(),
            &projection.manifest.declared_media_type,
            &projection.manifest.extension_hint,
            to_i64(
                projection.manifest.plaintext_size_bytes,
                crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionWriteRowPlaintextSizeBytes
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionWriteNowUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionWriteNowUnixMsStep2
            )?,
        ],
    )?;
    let mut existing_associations =
        list_file_project_associations_from_connection(connection, &projection.manifest.file_id)?;
    existing_associations.sort_by(|left, right| left.project_id.cmp(&right.project_id));
    let mut next_associations = projection.project_associations.iter().collect::<Vec<_>>();
    next_associations.sort_by(|left, right| left.project_id.cmp(&right.project_id));
    let associations_match = existing_associations.len() == next_associations.len()
        && existing_associations
            .iter()
            .zip(&next_associations)
            .all(|(existing, next)| {
                existing.file_id == next.file_id
                    && existing.space_id == next.space_id
                    && existing.project_id == next.project_id
                    && existing.associated_by == next.associated_by
            });
    if !associations_match {
        connection.execute(
            "DELETE FROM file_project_associations WHERE file_id = ?1",
            params![&projection.manifest.file_id],
        )?;
        for association in &projection.project_associations {
            connection.execute(
                r#"
                INSERT INTO file_project_associations (
                  file_id, space_id, project_id, associated_by, created_at_unix_ms, updated_at_unix_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![
                    &association.file_id,
                    association.space_id.as_str(),
                    &association.project_id,
                    &association.associated_by,
                    to_i64(now_unix_ms, crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionWriteNowUnixMsStep3)?,
                    to_i64(now_unix_ms, crate::StoreNumericField::FilesManifestSqlApplyRemoteFilesIndexProjectionInConnectionWriteNowUnixMsStep4)?,
                ],
            )?;
        }
    }
    Ok(manifest)
}

fn stored_manifest_matches_new(stored: &StoredFileManifestRow, next: &NewFileManifestRow) -> bool {
    stored_manifest_immutable_matches_new(stored, next) && stored.display_name == next.display_name
}

fn stored_manifest_immutable_matches_new(
    stored: &StoredFileManifestRow,
    next: &NewFileManifestRow,
) -> bool {
    stored.file_id == next.file_id
        && stored.space_id == next.space_id
        && stored.source_project_id == next.source_project_id
        && stored.origin_project_id == next.origin_project_id
        && stored.parent_folder_id == next.parent_folder_id
        && stored.delete_authority_account_id == next.delete_authority_account_id
        && stored.scope_id == next.scope_id
        && stored.revision_id == next.revision_id
        && stored.declared_media_type == next.declared_media_type
        && stored.extension_hint == next.extension_hint
        && stored.plaintext_size_bytes == next.plaintext_size_bytes
        && stored.encryption_frame_count == next.encryption_frame_count
        && stored.manifest_generation == next.manifest_generation
        && stored.key_commitment == next.key_commitment
        && stored.ciphertext_sha256 == next.ciphertext_sha256
        && stored.content_facts_json == next.content_facts_json
        && stored.preview == next.preview
}

fn load_file_project_association_from_connection(
    connection: &Connection,
    file_id: &str,
    project_id: &str,
) -> Result<Option<StoredFileProjectAssociation>, StoreError> {
    connection
        .query_row(
            r#"
            SELECT file_id, space_id, project_id, associated_by, created_at_unix_ms, updated_at_unix_ms
            FROM file_project_associations
            WHERE file_id = ?1 AND project_id = ?2
            "#,
            params![file_id, project_id],
            |row| {
                Ok(StoredFileProjectAssociation {
                    file_id: row.get("file_id")?,
                    space_id: row.get::<_, String>("space_id").map(Into::into)?,
                    project_id: row.get("project_id")?,
                    associated_by: row.get("associated_by")?,
                    created_at_unix_ms: u64_from_row(row.get("created_at_unix_ms")?)?,
                    updated_at_unix_ms: u64_from_row(row.get("updated_at_unix_ms")?)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub(crate) fn u64_from_row(value: i64) -> rusqlite::Result<u64> {
    u64::try_from(value).map_err(|std::num::TryFromIntError { .. }| {
        rusqlite::Error::IntegralValueOutOfRange(0, value)
    })
}

pub(crate) fn upsert_file_content_key_to_connection(
    connection: &mut Connection,
    key: NewFileContentKey,
) -> Result<(), StoreError> {
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesManifestSqlUpsertFileContentKeyToConnectionCheckClock,
        prior_cause: None,
    })?;
    let transaction = connection.transaction()?;
    upsert_file_content_key_in_connection(&transaction, &key, now_unix_ms)?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn upsert_file_content_key_in_connection(
    connection: &Connection,
    key: &NewFileContentKey,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_file_content_key(key)?;
    if let Some(existing) =
        load_file_content_key_from_connection(connection, &key.file_id, &key.revision_id)?
    {
        return if existing.expose_bytes() == key.content_key.expose_bytes() {
            Ok(())
        } else {
            Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            })
        };
    }
    connection.execute(
        "INSERT INTO file_content_keys (file_id, space_id, revision_id, content_key, created_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            &key.file_id,
            key.space_id.as_str(),
            &key.revision_id,
            key.content_key.expose_bytes().as_slice(),
            to_i64(now_unix_ms, crate::StoreNumericField::FilesManifestSqlUpsertFileContentKeyInConnectionWriteNowUnixMs)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn load_file_content_key_from_connection(
    connection: &Connection,
    file_id: &str,
    revision_id: &str,
) -> Result<Option<facets_crypto::FileContentKey>, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    let bytes = connection
        .query_row(
            "SELECT content_key FROM file_content_keys WHERE file_id = ?1 AND revision_id = ?2",
            params![file_id, revision_id],
            |row| row.get::<_, Vec<u8>>(0).map(zeroize::Zeroizing::new),
        )
        .optional()?;
    bytes
        .map(|bytes| {
            facets_crypto::FileContentKey::from_slice(&bytes).ok_or(
                StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                },
            )
        })
        .transpose()
}

pub(crate) fn upsert_file_upload_job_to_connection(
    connection: &mut Connection,
    job: NewFileUploadJob,
) -> Result<StoredFileUploadJob, StoreError> {
    let transaction = connection.transaction()?;
    let stored = upsert_file_upload_job_in_connection(
        &transaction,
        &job,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::FilesManifestSqlUpsertFileUploadJobToConnectionCheckClock,
            prior_cause: None,
        })?,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_file_upload_job_in_connection(
    connection: &Connection,
    job: &NewFileUploadJob,
    now_unix_ms: u64,
) -> Result<StoredFileUploadJob, StoreError> {
    validate_file_upload_job(job)?;
    crate::reject_scope_mutation_for_space_closure(connection, &job.scope_id)?;
    connection.execute(
        r#"
        INSERT INTO file_upload_jobs (
          job_id, file_id, revision_id, scope_id, relay_upload_session_id, retry_count,
          next_retry_after_unix_ms, last_failure, state, created_at_unix_ms, updated_at_unix_ms,
          relay_object_id, rendition
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(job_id) DO UPDATE SET
          file_id = excluded.file_id,
          revision_id = excluded.revision_id,
          rendition = excluded.rendition,
          scope_id = excluded.scope_id,
          relay_upload_session_id = excluded.relay_upload_session_id,
          relay_object_id = excluded.relay_object_id,
          retry_count = excluded.retry_count,
          next_retry_after_unix_ms = excluded.next_retry_after_unix_ms,
          last_failure = excluded.last_failure,
          state = excluded.state,
          updated_at_unix_ms = MAX(
            excluded.updated_at_unix_ms,
            file_upload_jobs.updated_at_unix_ms + 1
          )
        "#,
        params![
            &job.job_id,
            &job.file_id,
            &job.revision_id,
            job.scope_id.as_str(),
            &job.relay_upload_session_id,
            i64::from(job.retry_count),
            job.next_retry_after_unix_ms
                .map(|value| to_i64(
                    value,
                    crate::StoreNumericField::FilesManifestSqlUpsertFileUploadJobInConnectionWriteValue
                ))
                .transpose()?,
            &job.last_failure,
            file_upload_job_state_to_sql(job.state),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlUpsertFileUploadJobInConnectionWriteNowUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesManifestSqlUpsertFileUploadJobInConnectionWriteNowUnixMsStep2
            )?,
            &job.relay_object_id,
            job.rendition.as_str(),
        ],
    )?;
    let stored = load_file_upload_job_from_connection(connection, &job.job_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileUploadJobVanishedAfterUpsert,
        )
    })?;
    Ok(stored)
}

pub(crate) fn mark_file_upload_job_failed_if_current_to_connection(
    connection: &mut Connection,
    job: NewFileUploadJob,
    expected_updated_at_unix_ms: u64,
) -> Result<Option<StoredFileUploadJob>, StoreError> {
    validate_file_upload_job(&job)?;
    if !matches!(
        job.state,
        FileUploadJobState::FailedRetryable | FileUploadJobState::FailedClosed
    ) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let transaction = connection.transaction()?;
    let updated_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesManifestSqlMarkFileUploadJobFailedIfCurrentToConnectionCheckClock, prior_cause: None })?
        .max(expected_updated_at_unix_ms.saturating_add(1));
    let updated = transaction.execute(
        r#"
        UPDATE file_upload_jobs
        SET file_id = ?2,
            revision_id = ?3,
            scope_id = ?4,
            relay_upload_session_id = ?5,
            retry_count = ?6,
            next_retry_after_unix_ms = ?7,
            last_failure = ?8,
            state = ?9,
            updated_at_unix_ms = ?10,
            relay_object_id = COALESCE(relay_object_id, ?16)
        WHERE job_id = ?1
          AND updated_at_unix_ms = ?11
          AND state IN (?12, ?13, ?14, ?15)
          AND (relay_object_id IS NULL OR ?16 IS NULL OR relay_object_id = ?16)
          AND rendition = ?17
        "#,
        params![
            &job.job_id,
            &job.file_id,
            &job.revision_id,
            job.scope_id.as_str(),
            &job.relay_upload_session_id,
            i64::from(job.retry_count),
            job.next_retry_after_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::FilesManifestSqlMarkFileUploadJobFailedIfCurrentToConnectionWriteValue)).transpose()?,
            &job.last_failure,
            file_upload_job_state_to_sql(job.state),
            to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesManifestSqlMarkFileUploadJobFailedIfCurrentToConnectionWriteUpdatedAtUnixMs)?,
            to_i64(expected_updated_at_unix_ms, crate::StoreNumericField::FilesManifestSqlMarkFileUploadJobFailedIfCurrentToConnectionWriteExpectedUpdatedAtUnixMs)?,
            file_upload_job_state_to_sql(FileUploadJobState::PendingQuotaReservation),
            file_upload_job_state_to_sql(FileUploadJobState::FailedRetryable),
            file_upload_job_state_to_sql(FileUploadJobState::Uploading),
            file_upload_job_state_to_sql(FileUploadJobState::Finalizing),
            &job.relay_object_id,
            job.rendition.as_str(),
        ],
    )?;
    if updated == 0 {
        transaction.commit()?;
        return Ok(None);
    }
    if job.state == FileUploadJobState::FailedClosed {
        transaction.execute(
            r#"
            UPDATE file_upload_jobs
            SET state = ?1,
                next_retry_after_unix_ms = NULL,
                last_failure = ?2,
                updated_at_unix_ms = MAX(updated_at_unix_ms + 1, ?3)
            WHERE file_id = ?4
              AND revision_id = ?5
              AND job_id != ?6
              AND state NOT IN (?1, ?7)
            "#,
            params![
                file_upload_job_state_to_sql(FileUploadJobState::FailedClosed),
                &job.last_failure,
                to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesManifestSqlMarkFileUploadJobFailedIfCurrentToConnectionWriteUpdatedAtUnixMsStep2)?,
                &job.file_id,
                &job.revision_id,
                &job.job_id,
                file_upload_job_state_to_sql(FileUploadJobState::Completed),
            ],
        )?;
    }
    let stored = load_file_upload_job_from_connection(&transaction, &job.job_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileUploadJobVanishedAfterFailure,
        )
    })?;
    transaction.commit()?;
    Ok(Some(stored))
}

pub(crate) fn load_file_upload_job_from_connection(
    connection: &Connection,
    job_id: &str,
) -> Result<Option<StoredFileUploadJob>, StoreError> {
    if required_text_is_invalid(job_id) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        r#"
        SELECT job_id, file_id, revision_id, scope_id, relay_upload_session_id, retry_count,
          next_retry_after_unix_ms, last_failure, state, created_at_unix_ms, updated_at_unix_ms,
          relay_object_id, rendition
        FROM file_upload_jobs
        WHERE job_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![job_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let stored = StoredFileUploadJob {
        job_id: row.get("job_id")?,
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        rendition: FileRevisionRendition::parse(&row.get::<_, String>("rendition")?)
            .ok_or(StoreError::InvalidFileMaterializationState { cause: crate::StoreFileMaterializationCause::Direct })?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        relay_upload_session_id: row.get("relay_upload_session_id")?,
        relay_object_id: row.get("relay_object_id")?,
        retry_count: u32::try_from(from_i64(
            row.get("retry_count")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileUploadJobFromConnectionReadRetryCount,
        )?)
        .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
            field: crate::StoreNumericField::FilesManifestSqlLoadFileUploadJobFromConnectionCheckRetryCount, prior_cause: None })?,
        next_retry_after_unix_ms: row
            .get::<_, Option<i64>>("next_retry_after_unix_ms")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::FilesManifestSqlLoadFileUploadJobFromConnectionReadValue,
                )
            })
            .transpose()?,
        last_failure: row.get("last_failure")?,
        state: file_upload_job_state_from_sql(&row.get::<_, String>("state")?)?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileUploadJobFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesManifestSqlLoadFileUploadJobFromConnectionReadUpdatedAtUnixMs,
        )?,
    };
    validate_stored_file_upload_job(&stored)?;
    Ok(Some(stored))
}

pub(crate) fn file_upload_job_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.state IN ('pending_quota_reservation', 'failed_retryable')
               THEN COALESCE({row}.next_retry_after_unix_ms, {now}) END)"
    )
}

pub(crate) fn file_upload_jobs_due_sql(now: &str, lease: &str) -> String {
    format!(
        "SELECT job.job_id AS job_id,
                {due} AS attention_unix_ms
         FROM file_upload_jobs AS job
         WHERE {due} IS NOT NULL
           AND NOT (
             job.rendition = 'original'
             AND EXISTS (
               SELECT 1 FROM file_upload_jobs AS preview
               WHERE preview.file_id = job.file_id
                 AND preview.rendition = 'preview'
                 AND preview.state <> 'completed'
             )
           )",
        due = file_upload_job_due_at("job", now, lease),
    )
}

pub(crate) fn list_due_file_upload_job_ids_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<String>, StoreError> {
    let due = file_upload_jobs_due_sql("?1", "0");
    let mut statement = connection.prepare(&format!(
        "SELECT due.job_id FROM ({due}) AS due WHERE due.attention_unix_ms <= ?1"
    ))?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::FilesManifestSqlDueFileUploadJobsWriteNow,
    )?;
    let ids = statement
        .query_map(params![now], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

pub(crate) fn list_file_upload_jobs_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileUploadJob>, StoreError> {
    super::authority_sql::list_file_records_from_connection(
        connection,
        "SELECT job_id FROM file_upload_jobs ORDER BY updated_at_unix_ms ASC, job_id ASC",
        load_file_upload_job_from_connection,
        crate::StoreInvariantFailure::FileUploadJobMissingDuringList,
    )
}

pub(crate) fn hide_file_manifest_for_pending_permanent_delete_from_connection(
    connection: &mut Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    let transaction = connection.transaction()?;
    let pending = transaction
        .query_row(
            "SELECT 1 FROM file_manifest_tombstones
             WHERE file_id = ?1 AND reason = 'user-permanent-delete' AND state = 'delete_pending'",
            params![file_id],
            |_| Ok(()),
        )
        .optional()?;
    if pending.is_none() {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    transaction.execute(
        "DELETE FROM file_project_associations WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "DELETE FROM file_manifest_rows WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "UPDATE file_upload_jobs
         SET state = 'failed_closed', next_retry_after_unix_ms = NULL, last_failure = ?2,
             updated_at_unix_ms = updated_at_unix_ms + 1
         WHERE file_id = ?1 AND state <> 'completed' AND relay_upload_session_id IS NOT NULL",
        params![file_id, crate::FILE_PERMANENT_DELETE_TOMBSTONE_REASON],
    )?;
    transaction.execute(
        "DELETE FROM file_upload_jobs
         WHERE file_id = ?1 AND (state = 'completed' OR relay_upload_session_id IS NULL)",
        params![file_id],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn remove_file_manifest_state_for_tombstone_from_connection(
    connection: &mut Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    let transaction = connection.transaction()?;
    transaction.execute(
        "DELETE FROM file_project_associations WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "DELETE FROM file_manifest_rows WHERE file_id = ?1",
        params![file_id],
    )?;
    remove_file_encryption_frames_in_connection(&transaction, file_id)?;
    transaction.execute(
        "DELETE FROM file_content_keys WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.execute(
        "DELETE FROM file_upload_jobs WHERE file_id = ?1",
        params![file_id],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn file_upload_job_state_to_sql(state: FileUploadJobState) -> &'static str {
    match state {
        FileUploadJobState::PendingQuotaReservation => "pending_quota_reservation",
        FileUploadJobState::Uploading => "uploading",
        FileUploadJobState::Finalizing => "finalizing",
        FileUploadJobState::Completed => "completed",
        FileUploadJobState::FailedRetryable => "failed_retryable",
        FileUploadJobState::FailedClosed => "failed_closed",
    }
}

pub(crate) fn file_upload_job_state_from_sql(
    value: &str,
) -> Result<FileUploadJobState, StoreError> {
    match value {
        "pending_quota_reservation" => Ok(FileUploadJobState::PendingQuotaReservation),
        "uploading" => Ok(FileUploadJobState::Uploading),
        "finalizing" => Ok(FileUploadJobState::Finalizing),
        "completed" => Ok(FileUploadJobState::Completed),
        "failed_retryable" => Ok(FileUploadJobState::FailedRetryable),
        "failed_closed" => Ok(FileUploadJobState::FailedClosed),
        _ => Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        }),
    }
}

pub(crate) fn any_unfinished_file_upload_in_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM file_upload_jobs
                       WHERE state NOT IN ('completed', 'failed_closed'))",
        [],
        |row| row.get::<_, bool>(0),
    )?)
}
