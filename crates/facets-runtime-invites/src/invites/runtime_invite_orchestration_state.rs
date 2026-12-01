use super::DeliveredInviteDiscoverySnapshot;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

pub struct InviteOrchestrationState {
    discovery: Mutex<Option<DeliveredInviteDiscoverySnapshot>>,
    admission_lease_grants: Mutex<BTreeMap<String, Instant>>,
    #[cfg(any(test, feature = "test-support"))]
    roster_settlement: Mutex<crate::TestClaimedInviteRosterSettlement>,
    #[cfg(any(test, feature = "test-support"))]
    accepted_admission_replay: Mutex<Vec<(facets_sync::SyncEnvelope, u64)>>,
    #[cfg(any(test, feature = "test-support"))]
    accepted_admission_mls_artifacts: Mutex<Vec<facets_sync::SubmitMlsArtifact>>,
}

impl InviteOrchestrationState {
    pub fn new() -> Self {
        Self {
            discovery: Mutex::new(None),
            admission_lease_grants: Mutex::new(BTreeMap::new()),
            #[cfg(any(test, feature = "test-support"))]
            roster_settlement: Mutex::new(
                crate::TestClaimedInviteRosterSettlement::RequireConfiguredRelay,
            ),
            #[cfg(any(test, feature = "test-support"))]
            accepted_admission_replay: Mutex::new(Vec::new()),
            #[cfg(any(test, feature = "test-support"))]
            accepted_admission_mls_artifacts: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn discovery_snapshot(
        &self,
    ) -> Result<Option<DeliveredInviteDiscoverySnapshot>, crate::SyncGateRefusal> {
        let Ok(snapshot) = self.discovery.lock() else {
            return Err(crate::SyncGateRefusal::RuntimeStateUnavailable);
        };
        Ok(snapshot.clone())
    }

    pub(super) fn record_discovery_snapshot_if(
        &self,
        can_record: bool,
        snapshot: &DeliveredInviteDiscoverySnapshot,
    ) {
        if !can_record {
            return;
        }
        let mut current = self
            .discovery
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *current = Some(snapshot.clone());
    }

    pub(crate) fn record_admission_lease_grant(
        &self,
        client_mutation_id: &str,
        received_at: Instant,
    ) {
        self.admission_lease_grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(client_mutation_id.to_string(), received_at);
    }

    pub fn admission_lease_grant(&self, client_mutation_id: &str) -> Option<Instant> {
        self.admission_lease_grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(client_mutation_id)
            .copied()
    }

    pub fn clear_admission_lease_grant(&self, client_mutation_id: &str) {
        self.admission_lease_grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(client_mutation_id);
    }

    pub(crate) fn clear_discovery_snapshot(&self) {
        let mut snapshot = self
            .discovery
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *snapshot = None;
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_roster_settlement(
        &self,
    ) -> Result<crate::TestClaimedInviteRosterSettlement, crate::SyncGateRefusal> {
        self.roster_settlement
            .lock()
            .map(|settlement| settlement.clone())
            .map_err(|_| crate::SyncGateRefusal::RuntimeStateUnavailable)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn set_test_roster_settlement(&self, settlement: crate::TestClaimedInviteRosterSettlement) {
        let mut current = self
            .roster_settlement
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *current = settlement;
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn record_test_accepted_admission_replay(
        &self,
        replay: Vec<(facets_sync::SyncEnvelope, u64)>,
        mls_artifacts: Vec<facets_sync::SubmitMlsArtifact>,
    ) -> Result<(), crate::SyncGateRefusal> {
        self.accepted_admission_mls_artifacts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(mls_artifacts);
        self.accepted_admission_replay
            .lock()
            .map(|mut accepted| accepted.extend(replay))
            .map_err(|_| crate::SyncGateRefusal::RuntimeStateUnavailable)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_accepted_admission_mls_artifacts(&self) -> Vec<facets_sync::SubmitMlsArtifact> {
        self.accepted_admission_mls_artifacts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_accepted_admission_replay(
        &self,
    ) -> Result<Vec<(facets_sync::SyncEnvelope, u64)>, crate::SyncGateRefusal> {
        self.accepted_admission_replay
            .lock()
            .map(|accepted| accepted.clone())
            .map_err(|_| crate::SyncGateRefusal::RuntimeStateUnavailable)
    }
}

#[cfg(feature = "test-support")]
impl InviteOrchestrationState {
    pub fn poison_discovery_for_test(&self) {
        facets_runtime_foundation::test_support::poison_mutex_for_test(&self.discovery);
    }
}

#[cfg(feature = "test-support")]
impl InviteOrchestrationState {
    pub fn record_discovery_snapshot_if_for_test(
        &self,
        can_record: bool,
        snapshot: &DeliveredInviteDiscoverySnapshot,
    ) {
        self.record_discovery_snapshot_if(can_record, snapshot);
    }
}

impl InviteOrchestrationState {
    #[cfg(feature = "test-support")]
    pub fn discovery_snapshot_for_test(
        &self,
    ) -> Result<Option<DeliveredInviteDiscoverySnapshot>, crate::SyncGateRefusal> {
        self.discovery_snapshot()
    }
    #[cfg(feature = "test-support")]
    pub fn record_admission_lease_grant_for_test(
        &self,
        client_mutation_id: &str,
        received_at: Instant,
    ) {
        self.record_admission_lease_grant(client_mutation_id, received_at)
    }
    #[cfg(feature = "test-support")]
    pub fn clear_discovery_snapshot_for_test(&self) {
        self.clear_discovery_snapshot()
    }
}
