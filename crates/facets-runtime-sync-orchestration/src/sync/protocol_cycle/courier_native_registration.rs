use crate::sync::courier_registry_receive_host::CourierRegistryReceiveHost;
use crate::sync::courier_startup_registry::{
    CourierLogicalSelector, CourierNativeReceiverEntry, CourierOrderingPhase, CourierOuterLaneRule,
    CourierReceiverEntry, CourierRegisteredReceiver, CourierStreamDescriptor,
    COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
pub fn register_native_courier_receivers<H: CourierRegistryReceiveHost>(
    entries: &mut Vec<CourierRegisteredReceiver<H, H::DocumentPageParts>>,
) {
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "mls",
            selector: CourierLogicalSelector::DeletedSurface,
            envelope_kinds: &[
                facets_crypto::EnvelopeKind::Update,
                facets_crypto::EnvelopeKind::Snapshot,
            ],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterMlsOpen,
            precedence: 10,
        },
        receiver: CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Mls(
            receive_deleted_surface_courier_entry::<H>,
        )),
    });
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "sync",
            selector: CourierLogicalSelector::RemovedDeviceUpdate,
            envelope_kinds: &[facets_crypto::EnvelopeKind::Update],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterMlsOpen,
            precedence: 20,
        },
        receiver: CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::RemovedDevice(
            H::refuse_native_row_from_removed_device,
        )),
    });
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "mls",
            selector: CourierLogicalSelector::BoundedOpaque,
            envelope_kinds: &[
                facets_crypto::EnvelopeKind::Update,
                facets_crypto::EnvelopeKind::Snapshot,
            ],
            body_kinds: &[],
            outer_lane: CourierOuterLaneRule::PersistedNativeLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterMlsOpen,
            precedence: 70,
        },
        receiver: CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Mls(
            H::commit_generic_openmls_sync_application,
        )),
    });
}
fn receive_deleted_surface_courier_entry<H: CourierRegistryReceiveHost>(
    host: &H,
    processed: ProcessedOpenMlsSyncApplication,
    relay_sequence: u64,
    _origin_id: &str,
) -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError> {
    host.commit_openmls_sync_application_without_effect(processed, relay_sequence)
}
