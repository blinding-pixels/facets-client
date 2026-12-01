use std::collections::{BTreeMap, BTreeSet};

use facets_sync::SyncProtectionProfile;

pub(crate) const NATIVE_SIGNED_OPEN_AHEAD_LIMIT: u64 =
    facets_sync::SyncWireLane::MLS_LANE_SEQUENCE_WINDOW.receiver_open_ahead;
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeLaneContext {
    pub(crate) space_id: facets_sync::SpaceId,
    pub(crate) scope_id: facets_sync::ScopeId,
    pub(crate) lane_id: String,
    pub(crate) epoch: u64,
}

impl NativeLaneContext {
    pub(crate) fn processes_epoch(&self, epoch: u64) -> bool {
        epoch == self.epoch || Some(epoch) == self.epoch.checked_sub(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthenticatedNativeCarrierFact {
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub epoch: u64,
    pub protection_profile: SyncProtectionProfile,
    pub author_device_id: String,
    pub lane_sequence: u64,
    pub relay_sequence: u64,
    pub body_identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeReceiveReceiptFact {
    pub lane_sequence: u64,
    pub relay_sequence: u64,
    pub body_identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeSenderReceiveFacts {
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub epoch: u64,
    pub author_device_id: String,
    pub contiguous_sequence: u64,
    pub receipts: Vec<NativeReceiveReceiptFact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCarrierRejection {
    WrongSpace,
    WrongScope,
    WrongLane,
    WrongProfile,
    WrongEpoch,
    WrongAuthor,
    InvalidSenderFacts,
    InvalidOrdinal,
    InvalidRelaySequence,
    ConflictingCarriersForOrdinal,
    OrdinalAlreadyClaimedInPage,
    ConsumedFrontierReceiptMissing,
    ConsumedPreFrontierReceiptMissing,
    PreFrontierPublishedAfterReceiptedSuccessor,
    ConsumedOrdinalReceiptAmbiguous,
    ConsumedOrdinalBodyMismatch,
}

impl NativeCarrierRejection {
    pub(crate) fn diagnostic_detail(self) -> &'static str {
        match self {
            Self::WrongSpace => "native-carrier-wrong-space",
            Self::WrongScope => "native-carrier-wrong-scope",
            Self::WrongLane => "native-carrier-wrong-lane",
            Self::WrongProfile => "native-carrier-wrong-profile",
            Self::WrongEpoch => "native-carrier-wrong-epoch",
            Self::WrongAuthor => "native-carrier-wrong-author",
            Self::InvalidSenderFacts => "native-carrier-invalid-sender-facts",
            Self::InvalidOrdinal => "native-carrier-invalid-ordinal",
            Self::InvalidRelaySequence => "native-carrier-invalid-relay-sequence",
            Self::ConflictingCarriersForOrdinal => "native-carrier-conflicting-bodies-for-ordinal",
            Self::OrdinalAlreadyClaimedInPage => "native-carrier-multiple-ordinal-claims",
            Self::ConsumedFrontierReceiptMissing => {
                "native-carrier-consumed-frontier-receipt-missing"
            }
            Self::ConsumedPreFrontierReceiptMissing => {
                "native-carrier-consumed-pre-frontier-receipt-missing"
            }
            Self::PreFrontierPublishedAfterReceiptedSuccessor => {
                "native-carrier-pre-frontier-published-after-receipted-successor"
            }
            Self::ConsumedOrdinalReceiptAmbiguous => {
                "native-carrier-consumed-ordinal-receipt-ambiguous"
            }
            Self::ConsumedOrdinalBodyMismatch => "native-carrier-consumed-ordinal-body-mismatch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeCarrierDisposition {
    NextContiguous,
    ExactDuplicate,
    GapWithinBound {
        missing_sequence: u64,
        displacement: u64,
    },
    GapLimitExceeded {
        missing_sequence: u64,
        displacement: u64,
    },
    Rejected(NativeCarrierRejection),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeSlotSettlement {
    Apply,
    SettleExactDuplicate,
    SettleRefusal(facets_authority_judge::RowOutcome),
    Unsettled(facets_sync::RowVerdict),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeHeldSlotAttention {
    GenuineGap {
        missing_sequence: u64,
        gap_limit_exceeded: bool,
    },
    ConflictingCarrier,
    Contiguous,
}

impl NativeCarrierDisposition {
    pub(crate) fn held_slot_attention(&self) -> NativeHeldSlotAttention {
        match self {
            Self::GapWithinBound {
                missing_sequence, ..
            } => NativeHeldSlotAttention::GenuineGap {
                missing_sequence: *missing_sequence,
                gap_limit_exceeded: false,
            },
            Self::GapLimitExceeded {
                missing_sequence, ..
            } => NativeHeldSlotAttention::GenuineGap {
                missing_sequence: *missing_sequence,
                gap_limit_exceeded: true,
            },
            Self::Rejected(_) => NativeHeldSlotAttention::ConflictingCarrier,
            Self::NextContiguous | Self::ExactDuplicate => NativeHeldSlotAttention::Contiguous,
        }
    }

    pub(crate) fn slot_settlement(&self) -> NativeSlotSettlement {
        match self {
            Self::NextContiguous | Self::GapWithinBound { .. } => NativeSlotSettlement::Apply,
            Self::ExactDuplicate => NativeSlotSettlement::SettleExactDuplicate,
            Self::GapLimitExceeded { .. } => {
                NativeSlotSettlement::Unsettled(facets_sync::RowVerdict::Wait(
                    facets_sync::Wait::Data(facets_sync::DataWait::SenderGap),
                ))
            }
            Self::Rejected(rejection) => rejection.slot_settlement(),
        }
    }
    pub(crate) fn executes(&self) -> bool {
        match self.slot_settlement() {
            NativeSlotSettlement::Apply
            | NativeSlotSettlement::SettleExactDuplicate
            | NativeSlotSettlement::SettleRefusal(_) => true,
            NativeSlotSettlement::Unsettled(_) => false,
        }
    }

    pub(crate) fn observes_sender_gap(&self) -> bool {
        match self {
            Self::GapWithinBound { .. } | Self::GapLimitExceeded { .. } => true,
            Self::NextContiguous | Self::ExactDuplicate | Self::Rejected(_) => false,
        }
    }

    pub(crate) fn held_diagnostic_kind(&self) -> &'static str {
        match self {
            Self::GapWithinBound { .. } => "gap-within-bound",
            Self::GapLimitExceeded { .. } => "gap-limit-exceeded",
            Self::Rejected(_) => "rejected",
            Self::NextContiguous | Self::ExactDuplicate => "contiguous",
        }
    }

    pub(crate) fn carrier_diagnostic_detail(&self) -> Option<&'static str> {
        match self {
            Self::Rejected(rejection) => Some(rejection.diagnostic_detail()),
            Self::GapWithinBound { .. }
            | Self::GapLimitExceeded { .. }
            | Self::NextContiguous
            | Self::ExactDuplicate => None,
        }
    }
}

impl NativeCarrierRejection {
    pub(crate) fn slot_settlement(self) -> NativeSlotSettlement {
        NativeSlotSettlement::SettleRefusal(facets_authority_judge::RowOutcome::ConflictingCarrier)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassifiedNativeCarrier {
    pub carrier: AuthenticatedNativeCarrierFact,
    pub disposition: NativeCarrierDisposition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeSenderSchedule {
    pub epoch: u64,
    pub author_device_id: String,
    pub starting_contiguous_sequence: u64,
    pub planned_contiguous_sequence: u64,
    pub carriers: Vec<ClassifiedNativeCarrier>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct NativeLaneSchedule {
    pub senders: Vec<NativeSenderSchedule>,
    pub rejected: Vec<ClassifiedNativeCarrier>,
}

pub(crate) fn classify_native_lane_carriers(
    context: &NativeLaneContext,
    sender_facts: &[NativeSenderReceiveFacts],
    carriers: &[AuthenticatedNativeCarrierFact],
) -> NativeLaneSchedule {
    let mut facts_by_author_epoch = BTreeMap::new();
    let mut ambiguous_author_epochs = BTreeSet::new();
    for facts in sender_facts {
        let key = (facts.epoch, facts.author_device_id.as_str());
        if facts.scope_id != context.scope_id
            || facts.lane_id != context.lane_id
            || !context.processes_epoch(facts.epoch)
        {
            ambiguous_author_epochs.insert(key);
            continue;
        }
        if facts_by_author_epoch.insert(key, facts).is_some() {
            ambiguous_author_epochs.insert(key);
        }
    }

    let mut grouped = BTreeMap::<(u64, String), Vec<AuthenticatedNativeCarrierFact>>::new();
    let mut rejected = Vec::new();
    for carrier in carriers.iter().cloned() {
        let rejection = carrier_rejection(
            context,
            &carrier,
            &facts_by_author_epoch,
            &ambiguous_author_epochs,
        );
        if let Some(rejection) = rejection {
            rejected.push(ClassifiedNativeCarrier {
                carrier,
                disposition: NativeCarrierDisposition::Rejected(rejection),
            });
        } else {
            grouped
                .entry((carrier.epoch, carrier.author_device_id.clone()))
                .or_default()
                .push(carrier);
        }
    }

    let senders = grouped
        .into_iter()
        .map(|((epoch, author_device_id), mut carriers)| {
            carriers.sort_by(|left, right| {
                left.lane_sequence
                    .cmp(&right.lane_sequence)
                    .then_with(|| left.relay_sequence.cmp(&right.relay_sequence))
                    .then_with(|| left.body_identity.cmp(&right.body_identity))
            });
            schedule_sender(
                facts_by_author_epoch[&(epoch, author_device_id.as_str())],
                epoch,
                &author_device_id,
                carriers,
            )
        })
        .collect();

    NativeLaneSchedule { senders, rejected }
}

fn carrier_rejection<'a>(
    context: &NativeLaneContext,
    carrier: &AuthenticatedNativeCarrierFact,
    facts_by_author_epoch: &BTreeMap<(u64, &'a str), &'a NativeSenderReceiveFacts>,
    ambiguous_author_epochs: &BTreeSet<(u64, &'a str)>,
) -> Option<NativeCarrierRejection> {
    if carrier.space_id != context.space_id {
        return Some(NativeCarrierRejection::WrongSpace);
    }
    if carrier.scope_id != context.scope_id {
        return Some(NativeCarrierRejection::WrongScope);
    }
    if carrier.lane_id != context.lane_id {
        return Some(NativeCarrierRejection::WrongLane);
    }
    if carrier.protection_profile != SyncProtectionProfile::OpenMlsPrivateMessage {
        return Some(NativeCarrierRejection::WrongProfile);
    }
    if !context.processes_epoch(carrier.epoch) {
        return Some(NativeCarrierRejection::WrongEpoch);
    }
    if carrier.author_device_id.is_empty() {
        return Some(NativeCarrierRejection::WrongAuthor);
    }
    let key = (carrier.epoch, carrier.author_device_id.as_str());
    if ambiguous_author_epochs.contains(&key) {
        return Some(NativeCarrierRejection::InvalidSenderFacts);
    }
    if !facts_by_author_epoch.contains_key(&key) {
        return Some(NativeCarrierRejection::WrongAuthor);
    }
    if carrier.lane_sequence == 0 {
        return Some(NativeCarrierRejection::InvalidOrdinal);
    }
    if carrier.relay_sequence == 0 {
        return Some(NativeCarrierRejection::InvalidRelaySequence);
    }
    None
}

fn schedule_sender(
    facts: &NativeSenderReceiveFacts,
    epoch: u64,
    author_device_id: &str,
    carriers: Vec<AuthenticatedNativeCarrierFact>,
) -> NativeSenderSchedule {
    let starting_contiguous_sequence = facts.contiguous_sequence;
    let mut planned_contiguous_sequence = starting_contiguous_sequence;
    let mut classified = Vec::with_capacity(carriers.len());

    let mut remaining = carriers.as_slice();
    while let Some((first, rest)) = remaining.split_first() {
        let repeated = rest
            .iter()
            .take_while(|carrier| carrier.lane_sequence == first.lane_sequence)
            .count();
        let ordinal_count = repeated + 1;
        let (same_ordinal, tail) = remaining.split_at(ordinal_count);
        remaining = tail;

        let settles_within_receive_window = first.lane_sequence <= planned_contiguous_sequence
            || first
                .lane_sequence
                .saturating_sub(planned_contiguous_sequence)
                <= NATIVE_SIGNED_OPEN_AHEAD_LIMIT;
        if ordinal_count > 1
            && settles_within_receive_window
            && same_ordinal
                .iter()
                .any(|carrier| carrier.body_identity != first.body_identity)
        {
            classified.extend(same_ordinal.iter().cloned().map(|carrier| {
                ClassifiedNativeCarrier {
                    carrier,
                    disposition: NativeCarrierDisposition::Rejected(
                        NativeCarrierRejection::ConflictingCarriersForOrdinal,
                    ),
                }
            }));
            continue;
        }

        let mut carried_disposition: Option<NativeCarrierDisposition> = None;
        for carrier in same_ordinal.iter().cloned() {
            if let Some(carried) = &carried_disposition {
                let disposition = if carried.executes() {
                    NativeCarrierDisposition::ExactDuplicate
                } else {
                    carried.clone()
                };
                classified.push(ClassifiedNativeCarrier {
                    carrier,
                    disposition,
                });
                continue;
            }
            let has_recorded_receipt = facts
                .receipts
                .iter()
                .any(|receipt| receipt.lane_sequence == carrier.lane_sequence);
            let disposition = if has_recorded_receipt {
                match recorded_receipt_rejection(facts, &carrier) {
                    None => NativeCarrierDisposition::ExactDuplicate,
                    Some(rejection) => NativeCarrierDisposition::Rejected(rejection),
                }
            } else if carrier.lane_sequence <= planned_contiguous_sequence {
                if carrier.lane_sequence <= starting_contiguous_sequence {
                    match recorded_receipt_rejection(facts, &carrier) {
                        None => NativeCarrierDisposition::ExactDuplicate,
                        Some(rejection) => NativeCarrierDisposition::Rejected(rejection),
                    }
                } else {
                    NativeCarrierDisposition::Rejected(
                        NativeCarrierRejection::OrdinalAlreadyClaimedInPage,
                    )
                }
            } else {
                let next_sequence = planned_contiguous_sequence
                    .checked_add(1)
                    .expect("a larger u64 ordinal implies the frontier can advance");
                if carrier.lane_sequence == next_sequence {
                    planned_contiguous_sequence = carrier.lane_sequence;
                    NativeCarrierDisposition::NextContiguous
                } else {
                    let displacement = carrier.lane_sequence - planned_contiguous_sequence;
                    if displacement <= NATIVE_SIGNED_OPEN_AHEAD_LIMIT {
                        NativeCarrierDisposition::GapWithinBound {
                            missing_sequence: next_sequence,
                            displacement,
                        }
                    } else {
                        NativeCarrierDisposition::GapLimitExceeded {
                            missing_sequence: next_sequence,
                            displacement,
                        }
                    }
                }
            };
            carried_disposition = Some(disposition.clone());
            classified.push(ClassifiedNativeCarrier {
                carrier,
                disposition,
            });
        }
    }

    NativeSenderSchedule {
        epoch,
        author_device_id: author_device_id.to_string(),
        starting_contiguous_sequence,
        planned_contiguous_sequence,
        carriers: classified,
    }
}

fn recorded_receipt_rejection(
    facts: &NativeSenderReceiveFacts,
    carrier: &AuthenticatedNativeCarrierFact,
) -> Option<NativeCarrierRejection> {
    let mut matching_ordinal = facts
        .receipts
        .iter()
        .filter(|receipt| receipt.lane_sequence == carrier.lane_sequence);
    let Some(receipt) = matching_ordinal.next() else {
        return Some(if carrier.lane_sequence == facts.contiguous_sequence {
            NativeCarrierRejection::ConsumedFrontierReceiptMissing
        } else if carrier
            .lane_sequence
            .checked_add(1)
            .and_then(|successor_sequence| {
                let mut successor_receipts = facts
                    .receipts
                    .iter()
                    .filter(|receipt| receipt.lane_sequence == successor_sequence);
                let successor = successor_receipts.next()?;
                successor_receipts
                    .next()
                    .is_none()
                    .then_some(successor.relay_sequence)
            })
            .is_some_and(|successor_relay_sequence| {
                successor_relay_sequence < carrier.relay_sequence
            })
        {
            NativeCarrierRejection::PreFrontierPublishedAfterReceiptedSuccessor
        } else {
            NativeCarrierRejection::ConsumedPreFrontierReceiptMissing
        });
    };
    if matching_ordinal.next().is_some() {
        return Some(NativeCarrierRejection::ConsumedOrdinalReceiptAmbiguous);
    }
    if receipt.body_identity != carrier.body_identity {
        return Some(NativeCarrierRejection::ConsumedOrdinalBodyMismatch);
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkippableNativeStraggler {
    pub epoch: u64,
    pub author_device_id: String,
    pub lane_sequence: u64,
    pub relay_sequence: u64,
    pub body_identity: String,
}

pub(crate) fn resolve_skippable_stragglers(
    sender_facts: &[NativeSenderReceiveFacts],
    carrier_facts: &[AuthenticatedNativeCarrierFact],
    candidates: &[SkippableNativeStraggler],
) -> (Vec<SkippableNativeStraggler>, Option<u64>) {
    let mut skippable = Vec::new();
    let mut blocked: Option<u64> = None;
    let author_epochs = candidates
        .iter()
        .map(|candidate| (candidate.epoch, candidate.author_device_id.as_str()))
        .collect::<std::collections::BTreeSet<_>>();

    for (epoch, author_device_id) in author_epochs {
        let mut frontier = sender_facts
            .iter()
            .find(|facts| facts.epoch == epoch && facts.author_device_id == author_device_id)
            .map(|facts| facts.contiguous_sequence)
            .unwrap_or(0);
        let mut lane_candidates = candidates
            .iter()
            .filter(|candidate| {
                candidate.epoch == epoch && candidate.author_device_id == author_device_id
            })
            .collect::<Vec<_>>();
        lane_candidates.sort_by_key(|candidate| candidate.lane_sequence);
        for candidate in lane_candidates {
            if candidate.lane_sequence <= frontier {
                continue;
            }
            let claims_same_ordinal = carrier_facts.iter().any(|carrier| {
                carrier.author_device_id == candidate.author_device_id
                    && carrier.epoch == candidate.epoch
                    && carrier.lane_sequence == candidate.lane_sequence
            });
            if claims_same_ordinal || candidate.lane_sequence != frontier.saturating_add(1) {
                blocked = Some(blocked.map_or(candidate.relay_sequence, |current| {
                    current.min(candidate.relay_sequence)
                }));
                break;
            }
            frontier = candidate.lane_sequence;
            skippable.push(candidate.clone());
        }
    }
    skippable.sort_by_key(|candidate| candidate.relay_sequence);
    (skippable, blocked)
}

pub(crate) fn resolve_permanently_refused_skips(
    sender_facts: &[NativeSenderReceiveFacts],
    executable_carrier_facts: &[AuthenticatedNativeCarrierFact],
    candidates: &[SkippableNativeStraggler],
) -> (Vec<SkippableNativeStraggler>, Option<u64>) {
    let mut skippable = Vec::new();
    let mut blocked = None;
    let author_epochs = candidates
        .iter()
        .map(|candidate| (candidate.epoch, candidate.author_device_id.as_str()))
        .collect::<std::collections::BTreeSet<_>>();

    for (epoch, author_device_id) in author_epochs {
        let frontier = sender_facts
            .iter()
            .find(|facts| facts.epoch == epoch && facts.author_device_id == author_device_id)
            .map(|facts| facts.contiguous_sequence)
            .unwrap_or(0);
        let authorized_sequences = executable_carrier_facts
            .iter()
            .filter(|carrier| {
                carrier.epoch == epoch && carrier.author_device_id == author_device_id
            })
            .map(|carrier| carrier.lane_sequence)
            .collect::<std::collections::BTreeSet<_>>();
        let mut lane_candidates = candidates
            .iter()
            .filter(|candidate| {
                candidate.epoch == epoch && candidate.author_device_id == author_device_id
            })
            .collect::<Vec<_>>();
        lane_candidates.sort_by_key(|candidate| candidate.lane_sequence);
        for candidate in lane_candidates {
            if candidate.lane_sequence <= frontier
                || authorized_sequences.contains(&candidate.lane_sequence)
            {
                continue;
            }
            if candidate.lane_sequence - frontier > NATIVE_SIGNED_OPEN_AHEAD_LIMIT {
                blocked = Some(blocked.map_or(candidate.relay_sequence, |current: u64| {
                    current.min(candidate.relay_sequence)
                }));
                break;
            }
            skippable.push(candidate.clone());
        }
    }
    skippable.sort_by_key(|candidate| candidate.relay_sequence);
    (skippable, blocked)
}

pub(crate) fn resolve_permanently_refused_skips_from_schedule(
    sender_facts: &[NativeSenderReceiveFacts],
    schedule: &NativeLaneSchedule,
    candidates: &[SkippableNativeStraggler],
) -> (Vec<SkippableNativeStraggler>, Option<u64>) {
    let executable_carrier_facts = schedule
        .senders
        .iter()
        .flat_map(|sender| sender.carriers.iter())
        .filter(|classified| classified.disposition.executes())
        .map(|classified| classified.carrier.clone())
        .collect::<Vec<_>>();
    resolve_permanently_refused_skips(sender_facts, &executable_carrier_facts, candidates)
}
