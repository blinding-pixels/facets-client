use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use facets_sync::{SpaceAdmissionDocumentPartDigest, SpaceAdmissionDocumentPartListing, SpaceId};

const DOCUMENT_TAIL_CHECK_SPACING_MS: u64 = 60 * 60 * 1000;

#[derive(Clone)]
pub(crate) enum DocumentJoinPublicationSearch {
    Sweeping {
        epoch: u64,
        after: Option<SpaceAdmissionDocumentPartDigest>,
        pages_remaining: u64,
        complete: Vec<SpaceAdmissionDocumentPartListing>,
        revisiting: bool,
    },
    Selected {
        epoch: u64,
        complete: Vec<SpaceAdmissionDocumentPartListing>,
    },
}

#[derive(Default)]
pub struct DocumentJoinPublicationSearches {
    searches: Mutex<BTreeMap<(SpaceId, u64), DocumentJoinPublicationSearch>>,
    last_progress_unix_ms: Mutex<BTreeMap<SpaceId, u64>>,
    document_tail_checked_unix_ms: Mutex<BTreeMap<SpaceId, u64>>,
    pruned_history_probes: Mutex<BTreeMap<SpaceId, PrunedHistoryProbe>>,
}

#[derive(Clone, Copy)]
pub(crate) struct PrunedHistoryProbe {
    pub(crate) roster_epoch: u64,
    pub(crate) next_epoch: u64,
}

impl DocumentJoinPublicationSearches {
    pub(crate) fn resume(
        &self,
        space_id: &SpaceId,
        admission_epoch: u64,
    ) -> Option<DocumentJoinPublicationSearch> {
        self.searches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(space_id.clone(), admission_epoch))
            .cloned()
    }

    pub(crate) fn record_search(
        &self,
        space_id: &SpaceId,
        admission_epoch: u64,
        search: DocumentJoinPublicationSearch,
    ) {
        self.searches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((space_id.clone(), admission_epoch), search);
    }

    pub(crate) fn restart(&self, space_id: &SpaceId) {
        self.searches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(searched, _), _| searched != space_id);
    }

    pub(crate) fn record_install_progress(&self, space_id: &SpaceId, now_unix_ms: u64) {
        self.last_progress_unix_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(space_id.clone())
            .and_modify(|last| *last = (*last).max(now_unix_ms))
            .or_insert(now_unix_ms);
    }

    pub(crate) fn document_tail_check_due(&self, space_id: &SpaceId, now_unix_ms: u64) -> bool {
        let mut checked = self
            .document_tail_checked_unix_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let due = checked
            .get(space_id)
            .is_none_or(|last| now_unix_ms >= last.saturating_add(DOCUMENT_TAIL_CHECK_SPACING_MS));
        if due {
            checked.insert(space_id.clone(), now_unix_ms);
        }
        due
    }

    pub(crate) fn resume_pruned_history_probe(
        &self,
        space_id: &SpaceId,
        roster_epoch: u64,
    ) -> Option<u64> {
        self.pruned_history_probes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(space_id)
            .filter(|probe| probe.roster_epoch == roster_epoch)
            .map(|probe| probe.next_epoch)
    }

    pub(crate) fn record_pruned_history_probe(
        &self,
        space_id: &SpaceId,
        probe: Option<PrunedHistoryProbe>,
    ) {
        let mut probes = self
            .pruned_history_probes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match probe {
            Some(probe) => probes.insert(space_id.clone(), probe),
            None => probes.remove(space_id),
        };
    }

    pub(crate) fn last_install_progress_unix_ms(&self, space_id: &SpaceId) -> Option<u64> {
        self.last_progress_unix_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(space_id)
            .copied()
    }
}
