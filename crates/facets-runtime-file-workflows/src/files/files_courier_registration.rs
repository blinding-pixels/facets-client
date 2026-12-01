use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
pub trait FilesCourierReceiveHost {
    fn apply_received_openmls_files_tree_envelope(
        &self,
        public_data: &facets_sync::RelaySignedHeader,
        relay_sequence: u64,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>;
}
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::{
    CourierLogicalSelector, CourierNativeReceiverEntry, CourierOrderingPhase, CourierOuterLaneRule,
    CourierReceiverEntry, CourierRegisteredReceiver, CourierStreamDescriptor,
    COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
pub fn register_files_courier_receiver<H: FilesCourierReceiveHost, P>(
    entries: &mut Vec<CourierRegisteredReceiver<H, P>>,
) {
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "files",
            selector: CourierLogicalSelector::FilesTree,
            envelope_kinds: &[
                facets_crypto::EnvelopeKind::Update,
                facets_crypto::EnvelopeKind::Snapshot,
            ],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterMlsOpen,
            precedence: 40,
        },
        receiver: CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Replay(
            receive_files_courier_entry::<H, P>,
        )),
    });
}
fn receive_files_courier_entry<H: FilesCourierReceiveHost, P>(
    host: &H,
    public_data: &facets_sync::RelaySignedHeader,
    processed: ProcessedOpenMlsSyncApplication,
    relay_sequence: u64,
    _origin_id: &str,
) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
    host.apply_received_openmls_files_tree_envelope(public_data, relay_sequence, processed)
}
