use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::DocumentLaneReplayReceipt;
pub trait ProjectDocumentCourierReceiveHost<P> {
    fn commit_received_document_lane_body(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
        body: facets_crypto::ProjectDocumentEpochBody,
        relay_sequence: u64,
        removal_cutoff_replay: bool,
        page_parts: &mut P,
    ) -> Result<DocumentLaneReplayReceipt, crate::RuntimeStoreAccessError>;
}
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::{
    CourierLogicalSelector, CourierOrderingPhase, CourierOuterLaneRule, CourierReceiverEntry,
    CourierRegisteredReceiver, CourierStreamDescriptor, COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
pub fn register_document_courier_receivers<H: ProjectDocumentCourierReceiveHost<P>, P>(
    entries: &mut Vec<CourierRegisteredReceiver<H, P>>,
) {
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "project-documents",
            selector: CourierLogicalSelector::DocumentUpdate,
            envelope_kinds: &[facets_crypto::EnvelopeKind::Update],
            body_kinds: &[facets_crypto::ProjectDocumentBodyKind::Update],
            outer_lane: CourierOuterLaneRule::SpaceDocumentLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterDocumentSelfPublication,
            precedence: 30,
        },
        receiver: CourierReceiverEntry::DocumentBody(receive_document_update_courier_entry::<H, P>),
    });
    entries.push(CourierRegisteredReceiver {
        descriptor: CourierStreamDescriptor {
            owner_feature: "project-documents",
            selector: CourierLogicalSelector::DocumentUpdatePart,
            envelope_kinds: &[facets_crypto::EnvelopeKind::Update],
            body_kinds: &[facets_crypto::ProjectDocumentBodyKind::UpdatePart],
            outer_lane: CourierOuterLaneRule::SpaceDocumentLane,
            relay_routes: COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
            phase: CourierOrderingPhase::AfterDocumentSelfPublication,
            precedence: 40,
        },
        receiver: CourierReceiverEntry::DocumentBody(receive_document_update_courier_entry::<H, P>),
    });
}

fn receive_document_update_courier_entry<H: ProjectDocumentCourierReceiveHost<P>, P>(
    host: &H,
    authority: &facets_sync::SyncAuthorityState,
    envelope: &facets_sync::SyncEnvelope,
    public_data: &facets_sync::RelaySignedHeader,
    body: facets_crypto::ProjectDocumentEpochBody,
    relay_sequence: u64,
    removal_cutoff_replay: bool,
    page_parts: &mut P,
) -> Result<DocumentLaneReplayReceipt, crate::RuntimeStoreAccessError> {
    host.commit_received_document_lane_body(
        authority,
        envelope,
        public_data,
        body,
        relay_sequence,
        removal_cutoff_replay,
        page_parts,
    )
}
