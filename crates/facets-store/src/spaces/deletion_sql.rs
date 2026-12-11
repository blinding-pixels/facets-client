use crate::{validate_space_id, SpaceDeletionReport, StoreError};
use rusqlite::{params, Connection, TransactionBehavior};

pub const DELETE_SPACE_MUTATION_KIND: &str = "spaces.delete-space";
pub const FORGET_SPACE_MUTATION_KIND: &str = "spaces.forget-space";

pub(crate) fn delete_space_local_authority_graph_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    mutation: Option<&crate::NewShellMutationLedgerEntry>,
) -> Result<SpaceDeletionReport, StoreError> {
    validate_space_id(space_id)?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(entry) = mutation {
        if entry.request.mutation_kind != FORGET_SPACE_MUTATION_KIND {
            return Err(StoreError::ClientMutationConflict);
        }
        crate::validate_shell_mutation_entry(entry)?;
        if entry.request.scope != crate::ShellMutationScope::Space(space_id.clone()) {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::MutationScopeMismatch,
            ));
        }
        if crate::load_shell_mutation_replay(&transaction, &entry.request)?.is_some() {
            return Ok(SpaceDeletionReport {
                invite_rows_deleted: 0,
                device_admission_rows_deleted: 0,
                local_file_rows_deleted: 0,
            });
        }
    }
    let (forgettable, cleanup_in_progress) = transaction.query_row(
        "SELECT
            EXISTS (SELECT 1 FROM space_authority a WHERE a.space_id = ?1 AND (
                a.authority_state = 'closed' OR EXISTS (
                    SELECT 1 FROM vault_workspace_grants g
                    JOIN vault_account_binding b ON b.vault_id = g.vault_id AND b.account_subject = g.account_subject
                    JOIN vault_device_binding v ON v.vault_id = g.vault_id
                    JOIN space_member_authority m ON m.space_id = a.space_id AND m.participant_id = g.participant_id AND m.account_subject = g.account_subject
                    JOIN space_device_authority d ON d.space_id = a.space_id AND d.device_id = g.space_device_label AND d.participant_id = g.participant_id AND d.device_binding_id = v.device_binding_id AND d.account_subject = g.account_subject
                    WHERE g.space_id = a.space_id AND g.scope_id = a.sync_scope_id AND g.stream_id = a.sync_stream_id
                      AND d.admitted_at_epoch = (SELECT MAX(latest.admitted_at_epoch) FROM space_device_authority latest WHERE latest.space_id = a.space_id AND latest.device_id = g.space_device_label)
                      AND (g.grant_state = 'removal-pending'
                        OR (g.grant_state = 'revoked' AND m.membership_state = 'revoked' AND d.device_state = 'revoked' AND m.revoked_at_epoch = a.current_epoch AND d.revoked_at_epoch = m.revoked_at_epoch AND g.grant_epoch <= m.revoked_at_epoch)
                        OR (m.membership_state = 'active' AND m.revoked_at_epoch IS NULL AND d.device_state = 'revoked' AND d.revoked_at_epoch <= a.current_epoch AND g.grant_state IN ('active', 'revoked')))
                )
            )),
            EXISTS (SELECT 1 FROM space_authority a WHERE a.space_id = ?1 AND a.authority_state = 'closed' AND (
                (a.signed_cleanup_request IS NOT NULL AND a.cleanup_status IN ('pending', 'in-progress'))
                OR (a.signed_cleanup_request IS NULL AND EXISTS (
                    SELECT 1 FROM host_space_structure s JOIN vault_account_binding b ON b.account_subject = s.owner_account_subject WHERE s.space_id = a.space_id
                ))
            ))",
        params![space_id.as_str()],
        |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?)),
    )?;
    if !forgettable {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::ActiveMembershipForgetDenied,
        ));
    }
    if cleanup_in_progress {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::SpaceCleanupInProgress,
        ));
    }
    let local_file_rows_deleted = transaction.query_row(
        "SELECT COUNT(*) FROM file_manifest_rows
         WHERE space_id = ?1 OR scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
        |row| row.get::<_, usize>(0),
    )?;
    let invite_rows_deleted = transaction.query_row(
        "SELECT COUNT(*) FROM invite_authority WHERE space_id = ?1",
        params![space_id.as_str()],
        |row| row.get::<_, usize>(0),
    )?;
    let device_admission_request_count = transaction.query_row(
        "SELECT COUNT(*) FROM device_admission_request WHERE space_id = ?1",
        params![space_id.as_str()],
        |row| row.get::<_, usize>(0),
    )?;
    let device_admission_approval_count = transaction.query_row(
        "SELECT COUNT(*) FROM device_admission_approval WHERE space_id = ?1",
        params![space_id.as_str()],
        |row| row.get::<_, usize>(0),
    )?;

    delete_invite_and_admission_rows(&transaction, space_id)?;
    delete_space_local_content_in_connection(&transaction, space_id)?;
    super::space_purge_composition::purge_space_scope_in_transaction(&transaction, space_id)?;
    delete_space_structure_and_authority_rows(&transaction, space_id)?;
    if let Some(entry) = mutation {
        crate::insert_shell_mutation_ledger_entry_in_transaction(&transaction, entry)?;
    }
    transaction.commit()?;

    Ok(SpaceDeletionReport {
        invite_rows_deleted,
        device_admission_rows_deleted: device_admission_request_count
            + device_admission_approval_count,
        local_file_rows_deleted,
    })
}

pub(crate) fn delete_space_local_content_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    delete_background_rows(connection, space_id)?;
    crate::search::delete_search_rows_for_space_in_connection(connection, space_id)?;
    connection.execute(
        "DELETE FROM account_notifications WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    delete_file_rows(connection, space_id)?;
    delete_file_tree_rows(connection, space_id)?;
    delete_sync_content_rows(connection, space_id)?;
    connection.execute(
        "DELETE FROM host_project_structure WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM host_space_structure WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_invite_and_admission_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM invite_relay_package_upload_outbox
         WHERE invite_id IN (SELECT invite_id FROM invite_authority WHERE space_id = ?1)
            OR invite_id IN (SELECT request_id FROM device_admission_request WHERE space_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM delivered_invite_relay_material
         WHERE invite_id IN (SELECT invite_id FROM invite_authority WHERE space_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM invite_authority WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM device_admission_approval WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM device_admission_request WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM authority_grant_provenance WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_background_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM background_reminder_projections WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM background_reminder_intents WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM background_reminder_schedule_registrations WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM background_notification_journal WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_file_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM file_linked_deletion_notices WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM made_share_links WHERE space_id = ?1 OR scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM share_link_revocations WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_access_sessions
         WHERE scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_restore_state
         WHERE file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_materialization_journal
         WHERE scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_materialization_metadata
         WHERE scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_project_associations
         WHERE space_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_encryption_frames
         WHERE file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_content_keys
         WHERE space_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_upload_jobs
         WHERE scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_manifest_tombstones
         WHERE scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_manifest_rows WHERE space_id = ?1 OR scope_id = ?1)
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_manifest_rows
         WHERE space_id = ?1 OR scope_id = ?1
            OR file_id IN (SELECT file_id FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1)",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_authority_state WHERE space_id = ?1 OR scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_folder_nodes WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_file_tree_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM file_tree_file_node_mappings WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_tree_nodes WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_tree_snapshots WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_tree_operations WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM file_tree_projection_revisions WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_sync_content_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM local_surface_bindings WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM deleted_surface_streams WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM opaque_update_mutation_ledger WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM opaque_updates WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM opaque_update_writer_ids WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_document_join_installs WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM join_bundle_sends WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

fn delete_space_structure_and_authority_rows(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM membership_lifecycle_evidence WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM shell_mutation_ledger WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM vault_workspace_grants WHERE space_id = ?1 OR scope_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_membership_relay_roster_members WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_membership_relay_roster_state WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_membership_reconciliation_outbox WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_device_authority WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_member_authority WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    connection.execute(
        "DELETE FROM space_authority WHERE space_id = ?1 AND authority_state <> 'closed'",
        params![space_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn delete_unfinished_upload_files_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<String>, StoreError> {
    validate_space_id(space_id)?;
    let file_ids = {
        let mut statement = transaction.prepare(
            "SELECT DISTINCT manifest.file_id
             FROM file_manifest_rows manifest
             JOIN file_upload_jobs job
               ON job.file_id = manifest.file_id
              AND job.revision_id = manifest.revision_id
             WHERE manifest.space_id = ?1
               AND job.rendition = 'original'
               AND job.state <> 'completed'
             ORDER BY manifest.file_id",
        )?;
        let file_ids = statement
            .query_map(params![space_id.as_str()], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        file_ids
    };
    for file_id in &file_ids {
        for statement in [
            "DELETE FROM file_access_sessions WHERE file_id = ?1",
            "DELETE FROM file_materialization_journal WHERE file_id = ?1",
            "DELETE FROM file_materialization_metadata WHERE file_id = ?1",
            "DELETE FROM file_project_associations WHERE file_id = ?1",
            "DELETE FROM file_encryption_frames WHERE file_id = ?1",
            "DELETE FROM file_content_keys WHERE file_id = ?1",
            "DELETE FROM file_upload_jobs WHERE file_id = ?1",
            "DELETE FROM file_manifest_rows WHERE file_id = ?1",
        ] {
            transaction.execute(statement, params![file_id])?;
        }
    }
    Ok(file_ids)
}

pub(crate) fn delete_space_membership_reconciliation_jobs_for_space_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM space_membership_reconciliation_outbox WHERE space_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}
