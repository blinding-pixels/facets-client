use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProjectionReceiveOutcome;
pub trait SpacesCourierReceiveHost<P> {
    fn apply_received_openmls_projection_update(
        &self,
        space_id: &facets_sync::SpaceId,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<ProjectionReceiveOutcome, facets_store::StoreError>;
}
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::{
    CourierLogicalSelector, CourierNativeReceiverEntry, CourierOrderingPhase, CourierOuterLaneRule,
    CourierReceiverEntry, CourierRegisteredReceiver, CourierStreamDescriptor,
    COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
pub fn register_spaces_courier_receivers<H: SpacesCourierReceiveHost<P>, P>(
    entries: &mut Vec<CourierRegisteredReceiver<H, P>>,
) {
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "spaces",
            selector: CourierLogicalSelector::SpaceAuthorityUpdate,
            envelope_kinds: &[
                facets_crypto::EnvelopeKind::Update,
                facets_crypto::EnvelopeKind::Snapshot,
            ],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterMlsOpen,
            precedence: 60,
        },
        receiver: CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Projection(
            receive_space_update_courier_entry::<H, P>,
        )),
    });
}
fn receive_space_update_courier_entry<H: SpacesCourierReceiveHost<P>, P>(
    host: &H,
    authority: &facets_sync::SyncAuthorityState,
    _public_data: &facets_sync::RelaySignedHeader,
    processed: ProcessedOpenMlsSyncApplication,
    relay_sequence: u64,
    origin_id: &str,
) -> Result<ProjectionReceiveOutcome, facets_store::StoreError> {
    host.apply_received_openmls_projection_update(
        &authority.space_id,
        processed,
        relay_sequence,
        origin_id,
    )
}
