use crate::StoreError;
use rusqlite::{params, Transaction};

pub(crate) fn purge_space_delivery_rows_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_relay_history WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_lane_exchange_attempts WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_outbox WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_lane_sender_state WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_native_receive_receipts WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_native_receive_frontiers WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_pending_parts WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_route_receipts WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn purge_fresh_rejoin_delivery_rows_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_lane_publication_receipts WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_native_receive_receipts WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_native_receive_frontiers WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_pending_parts WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_route_receipts WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_relay_history WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_lane_exchange_attempts WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn purge_surface_stream_delivery_rows_in_transaction(
    transaction: &Transaction<'_>,
    binding: &crate::NewSurfaceBinding,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM local_surface_bindings
         WHERE scope_id = ?1 AND binding_key = ?2 AND stream_id = ?3",
        params![
            binding.scope_id.as_str(),
            &binding.binding_key,
            &binding.stream_id
        ],
    )?;
    transaction.execute(
        "DELETE FROM opaque_update_mutation_ledger
         WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    transaction.execute(
        "DELETE FROM opaque_updates WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    transaction.execute(
        "DELETE FROM opaque_update_writer_ids WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    crate::delete_logical_document_sync_state_in_transaction(
        transaction,
        &binding.scope_id,
        &binding.stream_id,
    )?;
    transaction.execute(
        "DELETE FROM sync_outbox WHERE scope_id = ?1 AND COALESCE(native_logical_stream_id, stream_id) = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    Ok(())
}
