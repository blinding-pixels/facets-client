use crate::runtime_foundation::spaces_membership_catchup_contracts::{
    FrozenHeadAhead, FrozenHeadLane,
};

pub fn frozen_head_lane_cursor(
    store: &mut dyn crate::LocalRuntimeStore,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<u64, facets_store::StoreError> {
    match FrozenHeadLane::of_stream(stream_id) {
        FrozenHeadLane::Document => Ok(store
            .load_document_route_cursor(scope_id, stream_id)?
            .map_or(0, |cursor| cursor.accepted_cursor_sequence)),
        FrozenHeadLane::Native => Ok(store
            .load_sync_accepted_cursor_sequence(scope_id, stream_id)?
            .unwrap_or_default()),
    }
}

pub fn own_receipted_rows_fill_frozen_gap(
    store: &mut dyn crate::LocalRuntimeStore,
    scope_id: &facets_sync::ScopeId,
    head: &facets_sync::ScopeFrozenRelayHead,
    accepted_cursor_sequence: u64,
) -> Result<bool, facets_store::StoreError> {
    store.own_publications_fill_relay_range(
        scope_id,
        &head.stream_id,
        accepted_cursor_sequence,
        head.relay_sequence,
    )
}

pub fn first_frozen_head_ahead(
    store: &mut dyn crate::LocalRuntimeStore,
    scope_id: &facets_sync::ScopeId,
    frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
) -> Result<Option<FrozenHeadAhead>, facets_store::StoreError> {
    for head in frozen_heads {
        let accepted_cursor_sequence = frozen_head_lane_cursor(store, scope_id, &head.stream_id)?;
        if !own_receipted_rows_fill_frozen_gap(store, scope_id, head, accepted_cursor_sequence)? {
            return Ok(Some(FrozenHeadAhead {
                lane: FrozenHeadLane::of_stream(&head.stream_id),
                relay_sequence: head.relay_sequence,
                accepted_cursor_sequence,
            }));
        }
    }
    Ok(None)
}
