use facets_crypto::{EnvelopeHeadAttestation, MAX_HEAD_ATTESTATION_ENTRIES};
use facets_store::StoreError;
use std::collections::{BTreeMap, BTreeSet};

mod head_attestation_policy {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum HeadAttestationCoverage {
        Complete,
        BoundedBestEffort,
    }
}
pub(crate) use head_attestation_policy::HeadAttestationCoverage;

pub(crate) fn author_head_attestation(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &mut dyn crate::LocalRuntimeStore,
    active_device_ids: &BTreeSet<&str>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
    author_device_id: &str,
    author_lane_sequence: u64,
    coverage: HeadAttestationCoverage,
) -> Result<EnvelopeHeadAttestation, StoreError> {
    if author_device_id.trim().is_empty() || author_lane_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    if coverage == HeadAttestationCoverage::Complete
        && active_device_ids.len() > MAX_HEAD_ATTESTATION_ENTRIES
    {
        return Err(StoreError::HeadAttestationCoverageExceeded);
    }

    let persisted_frontiers =
        store.list_native_receive_lane_frontiers(scope_id, stream_id, epoch)?;
    let mut highest_seen = persisted_frontiers
        .iter()
        .filter(|frontier| {
            frontier.author_device_id != author_device_id
                && frontier.highest_observed_sequence > 0
                && active_device_ids.contains(frontier.author_device_id.as_str())
        })
        .map(|frontier| {
            (
                frontier.author_device_id.clone(),
                frontier.highest_observed_sequence,
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut contiguous_frontier = persisted_frontiers
        .into_iter()
        .filter(|frontier| {
            frontier.author_device_id != author_device_id
                && frontier.contiguous_sequence > 0
                && active_device_ids.contains(frontier.author_device_id.as_str())
        })
        .map(|frontier| (frontier.author_device_id, frontier.contiguous_sequence))
        .collect::<BTreeMap<_, _>>();
    if coverage == HeadAttestationCoverage::BoundedBestEffort {
        loop {
            let covered_devices = highest_seen
                .keys()
                .chain(contiguous_frontier.keys())
                .collect::<BTreeSet<_>>();
            if covered_devices.len() < MAX_HEAD_ATTESTATION_ENTRIES {
                break;
            }
            let Some(device_id) = covered_devices.last().map(|device_id| (*device_id).clone())
            else {
                break;
            };
            highest_seen.remove(&device_id);
            contiguous_frontier.remove(&device_id);
        }
    }
    highest_seen
        .entry(author_device_id.to_string())
        .and_modify(|current| *current = (*current).max(author_lane_sequence))
        .or_insert(author_lane_sequence);
    contiguous_frontier
        .entry(author_device_id.to_string())
        .and_modify(|current| *current = (*current).max(author_lane_sequence))
        .or_insert(author_lane_sequence);

    let attestation = EnvelopeHeadAttestation {
        highest_seen,
        contiguous_frontier,
    };
    attestation.validate().map_err(|error| {
 diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_HEAD_ATTESTATION_VALIDATE, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_BINDING,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_HEAD_ATTESTATION_VALIDATE,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }
    })?;
    Ok(attestation)
}
