use facets_sync::{AsyncRelayTransport, ReplayRequest, SyncEnvelope};

pub(crate) const ADMISSION_HISTORY_SCAN_PAGE_SIZE: u64 = 500;

pub(crate) fn next_admission_history_page_limit(
    after_sequence: u64,
    head_sequence: u64,
) -> Option<u64> {
    (after_sequence < head_sequence).then(|| {
        head_sequence
            .saturating_sub(after_sequence)
            .min(ADMISSION_HISTORY_SCAN_PAGE_SIZE)
    })
}

#[derive(Debug)]
pub(crate) enum AdmissionHistoryScanError<E> {
    HistoryUnavailable,
    HistoryWithheldPosition,
    Transport(E),
}

#[derive(Debug, Default)]
pub(crate) struct AdmissionControlHistoryScan {
    pub admission: Option<(SyncEnvelope, u64)>,
    pub scanned: usize,
    pub non_matching: usize,
}

pub(crate) async fn scan_history_for_unique_admission_control<T>(
    transport: &mut T,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    admitted_epoch: u64,
    after_sequence: u64,
    head_sequence: u64,
    head_epoch: Option<u64>,
    expected_history_generation: Option<&str>,
    device_label: Option<&str>,
) -> Result<AdmissionControlHistoryScan, AdmissionHistoryScanError<T::Error>>
where
    T: AsyncRelayTransport + ?Sized,
{
    if scope_id.trim().is_empty() || stream_id.trim().is_empty() || admitted_epoch == 0 {
        return Err(AdmissionHistoryScanError::HistoryUnavailable);
    }
    if after_sequence > head_sequence {
        return Err(AdmissionHistoryScanError::HistoryUnavailable);
    }
    let checks_generation = transport.supports_history_generation();
    let mut scan = AdmissionControlHistoryScan::default();
    let mut previous_sequence = after_sequence;

    'pages: while let Some(page_limit) =
        next_admission_history_page_limit(previous_sequence, head_sequence)
    {
        let page = transport
            .replay_async(ReplayRequest {
                scope_id: scope_id.clone(),
                stream_id: stream_id.to_string(),
                epoch: None,
                after_relay_sequence: Some(previous_sequence),
                accepted_relay_sequence: None,
                accepted_epoch: None,
                limit: Some(page_limit),
                device_label: device_label.map(str::to_string),
            })
            .await
            .map_err(AdmissionHistoryScanError::Transport)?;
        if checks_generation && transport.last_history_generation() != expected_history_generation {
            return Err(AdmissionHistoryScanError::HistoryUnavailable);
        }
        if page.relay_sequences.len() != page.envelopes.len()
            || page.envelopes.len() as u64 > page_limit
        {
            return Err(AdmissionHistoryScanError::HistoryUnavailable);
        }
        if page.envelopes.is_empty() {
            if scan.admission.is_none() {
                break;
            }
            return Err(AdmissionHistoryScanError::HistoryUnavailable);
        }

        for (envelope, relay_sequence) in page.envelopes.into_iter().zip(page.relay_sequences) {
            if relay_sequence > head_sequence {
                break 'pages;
            }
            let accepted = relay_sequence > previous_sequence;
            if !accepted || envelope.scope_id != *scope_id || envelope.stream_id != stream_id {
                return Err(AdmissionHistoryScanError::HistoryUnavailable);
            }
            previous_sequence = relay_sequence;
            scan.scanned = scan.scanned.saturating_add(1);
            if envelope.kind != facets_crypto::EnvelopeKind::Control
                || envelope.epoch != admitted_epoch
            {
                scan.non_matching = scan.non_matching.saturating_add(1);
                continue;
            }
            if scan.admission.replace((envelope, relay_sequence)).is_some() {
                return Err(AdmissionHistoryScanError::HistoryUnavailable);
            }
        }
    }

    if scan.admission.is_none() && head_epoch.is_some_and(|epoch| epoch >= admitted_epoch) {
        return Err(AdmissionHistoryScanError::HistoryWithheldPosition);
    }
    Ok(scan)
}
