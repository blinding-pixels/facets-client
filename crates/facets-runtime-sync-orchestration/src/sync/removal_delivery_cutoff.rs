use facets_store::StoreError;
use facets_sync::{ScopeFrozenRelayHead, SyncAuthorityState};

use crate::MlsArtifactReceiveError;

impl<H: crate::sync::SyncAuthorityProgressionHost>
    crate::sync::RuntimeSyncAuthorityProgression<'_, H>
{
    pub fn refuse_native_row_from_removed_device(
        &self,
        authority: &SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
    ) -> Result<(), StoreError> {
        let coordinates = native_receive.ok_or(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        })?;
        self.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::REPLAY_REMOVAL_CUTOFF_REQUIRED,
            crate::RuntimeDiagnosticErrorClass::NATIVE_REMOVED_AUTHOR_ROW_REFUSED,
            false,
        );
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .commit_refused_native_receive_receipt(
                &authority.scope_id,
                &authority.stream_id,
                authority.accepted_epoch,
                envelope.epoch,
                &coordinates.author_device_id,
                envelope.lane_sequence,
                relay_sequence,
                &coordinates.body_identity,
                coordinates.safe_cursor_sequence,
            )
            .map(|_| ())
    }
}

pub(crate) fn removal_lane_cursor(
    runtime: &crate::sync::RuntimeSyncAuthorityProgression<
        '_,
        impl crate::sync::SyncAuthorityProgressionHost,
    >,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<u64, MlsArtifactReceiveError> {
    let mut store = runtime
        .store
        .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
        .map_err(|error| {
            MlsArtifactReceiveError::Store(
                facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
            )
        })?;
    frozen_head_lane_cursor(store.as_mut(), scope_id, stream_id)
        .map_err(|error| MlsArtifactReceiveError::Store(error.into()))
}

pub fn unresolved_removal_cutoff(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    frozen_heads: &[ScopeFrozenRelayHead],
    removes_this_device: bool,
) -> Result<Option<FrozenHeadAhead>, MlsArtifactReceiveError> {
    let heads = removal_cut_heads(stream_id, frozen_heads)?;
    let required = if removes_this_device {
        &heads[..]
    } else {
        &heads[..1]
    };
    first_removal_frozen_head_ahead(diagnostics, store, scope_id, required)
}

pub fn unresolved_removal_authoring_cut(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    frozen_heads: &[ScopeFrozenRelayHead],
) -> Result<Option<FrozenHeadAhead>, MlsArtifactReceiveError> {
    first_removal_frozen_head_ahead(
        diagnostics,
        store,
        scope_id,
        &removal_cut_heads(stream_id, frozen_heads)?,
    )
}

fn removal_cut_heads(
    stream_id: &str,
    frozen_heads: &[ScopeFrozenRelayHead],
) -> Result<[ScopeFrozenRelayHead; 2], MlsArtifactReceiveError> {
    let native_head = frozen_heads
        .iter()
        .find(|head| head.stream_id == stream_id)
        .ok_or_else(removal_manifest_binding_invalid)?;
    let document_head = frozen_heads
        .iter()
        .find(|head| FrozenHeadLane::of_stream(&head.stream_id) == FrozenHeadLane::Document)
        .ok_or_else(removal_manifest_binding_invalid)?;
    Ok([native_head.clone(), document_head.clone()])
}

fn first_removal_frozen_head_ahead(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    scope_id: &facets_sync::ScopeId,
    heads: &[ScopeFrozenRelayHead],
) -> Result<Option<FrozenHeadAhead>, MlsArtifactReceiveError> {
    let mut store = store
        .main_store_handle_lock_or_record_unavailable(diagnostics)
        .map_err(|error| {
            MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
        })?;
    first_frozen_head_ahead(store.as_mut(), scope_id, heads)
        .map_err(|error| MlsArtifactReceiveError::Store(error.into()))
}

fn removal_manifest_binding_invalid() -> MlsArtifactReceiveError {
    MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(
        crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_BINDING_INVALID,
    ))
}

pub use facets_runtime_foundation::runtime_foundation::relay_lane_read_through::{
    first_frozen_head_ahead, frozen_head_lane_cursor,
};
pub use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::{
    FrozenHeadAhead, FrozenHeadLane,
};

pub use facets_runtime_foundation::RemovedDeviceRowLine;
