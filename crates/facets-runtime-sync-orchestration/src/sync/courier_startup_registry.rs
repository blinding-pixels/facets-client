use super::courier_registry_receive_host::CourierRegistryReceiveHost;
use facets_crypto::{EnvelopeKind, ProjectDocumentBodyKind};
pub use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::{
    CourierLogicalSelector, CourierNativeReceiverEntry, CourierOrderingPhase, CourierOuterLaneRule,
    CourierReceiverEntry, CourierRegisteredReceiver, CourierStreamDescriptor,
    COURIER_SHARED_RELAY_ROUTE_TEMPLATES,
};
pub struct CourierStartupRegistry<H: CourierRegistryReceiveHost> {
    entries: Box<[CourierRegisteredReceiver<H, H::DocumentPageParts>]>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourierRegistrationError {
    DuplicateSelector,
    AmbiguousSelectorPrecedence,
    MissingRequiredFamily,
    InvalidLaneKindPairing,
    InvalidReceiverKind,
    InvalidOrdering,
}

impl<H: CourierRegistryReceiveHost> CourierStartupRegistry<H> {
    pub fn freeze(
        mut entries: Vec<CourierRegisteredReceiver<H, H::DocumentPageParts>>,
    ) -> Result<Self, CourierRegistrationError> {
        let required = [
            CourierLogicalSelector::Control,
            CourierLogicalSelector::DeletedSurface,
            CourierLogicalSelector::RemovedDeviceUpdate,
            CourierLogicalSelector::FilesTree,
            CourierLogicalSelector::SpaceAuthorityUpdate,
            CourierLogicalSelector::BoundedOpaque,
            CourierLogicalSelector::DocumentUpdate,
            CourierLogicalSelector::DocumentUpdatePart,
        ];
        for (index, entry) in entries.iter().enumerate() {
            let d = &entry.descriptor;
            for other in &entries[..index] {
                if d.selector == other.descriptor.selector {
                    return Err(CourierRegistrationError::DuplicateSelector);
                }
                if d.phase == other.descriptor.phase && d.precedence == other.descriptor.precedence
                {
                    return Err(CourierRegistrationError::AmbiguousSelectorPrecedence);
                }
            }
            let expected_body = d.selector.document_kind();
            let expected_lane = if expected_body.is_some() {
                CourierOuterLaneRule::SpaceDocumentLane
            } else {
                CourierOuterLaneRule::PersistedNativeLane
            };
            let kinds_valid = match expected_body {
                Some(kind) => d.body_kinds == [kind] && d.envelope_kinds == [EnvelopeKind::Update],
                None => {
                    d.body_kinds.is_empty()
                        && d.envelope_kinds
                            == if d.selector == CourierLogicalSelector::Control {
                                &[EnvelopeKind::Control][..]
                            } else if d.selector == CourierLogicalSelector::RemovedDeviceUpdate {
                                &[EnvelopeKind::Update][..]
                            } else {
                                &[EnvelopeKind::Update, EnvelopeKind::Snapshot][..]
                            }
                }
            };
            if d.outer_lane != expected_lane || !kinds_valid {
                return Err(CourierRegistrationError::InvalidLaneKindPairing);
            }
            let receiver_valid = match (&entry.receiver, d.selector) {
                (
                    CourierReceiverEntry::GuardTakingControl { .. },
                    CourierLogicalSelector::Control,
                )
                | (
                    CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Mls(_)),
                    CourierLogicalSelector::DeletedSurface | CourierLogicalSelector::BoundedOpaque,
                )
                | (
                    CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::RemovedDevice(
                        _,
                    )),
                    CourierLogicalSelector::RemovedDeviceUpdate,
                )
                | (
                    CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Replay(_)),
                    CourierLogicalSelector::FilesTree,
                )
                | (
                    CourierReceiverEntry::NativeLogical(CourierNativeReceiverEntry::Projection(_)),
                    CourierLogicalSelector::SpaceAuthorityUpdate,
                ) => true,
                (CourierReceiverEntry::DocumentBody(_), _) => expected_body.is_some(),
                _ => false,
            };
            if !receiver_valid {
                return Err(CourierRegistrationError::InvalidReceiverKind);
            }
            let expected_phase = if expected_body.is_some() {
                CourierOrderingPhase::AfterDocumentSelfPublication
            } else if d.selector == CourierLogicalSelector::Control {
                CourierOrderingPhase::BeforeMlsOpen
            } else {
                CourierOrderingPhase::AfterMlsOpen
            };
            if d.phase != expected_phase || d.precedence != d.selector.required_precedence() {
                return Err(CourierRegistrationError::InvalidOrdering);
            }
        }
        if required.iter().any(|selector| {
            !entries
                .iter()
                .any(|entry| entry.descriptor.selector == *selector)
        }) {
            return Err(CourierRegistrationError::MissingRequiredFamily);
        }
        entries.sort_by_key(|entry| (entry.descriptor.phase, entry.descriptor.precedence));
        Ok(Self {
            entries: entries.into_boxed_slice(),
        })
    }
    pub fn entries(&self) -> &[CourierRegisteredReceiver<H, H::DocumentPageParts>] {
        &self.entries
    }
    pub(crate) fn control(
        &self,
        kind: EnvelopeKind,
    ) -> Option<&CourierRegisteredReceiver<H, H::DocumentPageParts>> {
        (kind == EnvelopeKind::Control).then(|| self.entry(CourierLogicalSelector::Control))
    }

    pub(crate) fn entry(
        &self,
        selector: CourierLogicalSelector,
    ) -> &CourierRegisteredReceiver<H, H::DocumentPageParts> {
        self.entries
            .iter()
            .find(|entry| entry.descriptor.selector == selector)
            .expect("required courier receiver was validated at startup")
    }
    pub(crate) fn select_logical(
        &self,
        stream_id: &str,
        envelope_kind: EnvelopeKind,
        deleted: bool,
        removed_device: bool,
    ) -> &CourierRegisteredReceiver<H, H::DocumentPageParts> {
        self.entries
            .iter()
            .find(|entry| match entry.descriptor.selector {
                CourierLogicalSelector::Control => false,
                CourierLogicalSelector::DeletedSurface => deleted,
                CourierLogicalSelector::RemovedDeviceUpdate => {
                    envelope_kind == EnvelopeKind::Update && removed_device
                }
                CourierLogicalSelector::FilesTree => {
                    stream_id.starts_with(facets_sync::FILES_TREE_STREAM_PREFIX)
                }
                CourierLogicalSelector::SpaceAuthorityUpdate => {
                    stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID
                }
                CourierLogicalSelector::BoundedOpaque => true,
                _ => false,
            })
            .expect("bounded opaque fallback was validated at startup")
    }

    pub fn select_document(
        &self,
        kind: ProjectDocumentBodyKind,
    ) -> &CourierRegisteredReceiver<H, H::DocumentPageParts> {
        self.entries
            .iter()
            .find(|entry| entry.descriptor.selector.document_kind() == Some(kind))
            .expect("every document body kind was validated at startup")
    }
}
