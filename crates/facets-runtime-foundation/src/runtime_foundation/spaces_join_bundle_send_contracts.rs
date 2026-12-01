use facets_sync::SpaceId;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JoinBundleSendKey {
    pub space_id: SpaceId,
    pub target_epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinBundleLaneHeads {
    pub native_relay_sequence: u64,
    pub document_relay_sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinBundleSendRequestOutcome {
    Sent,
    Ended,
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeJoinBundleSendActivity {
    pub recipient: Option<String>,
    pub percent: u8,
    pub refused_over_byte_cap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrunedHistorySnapshot {
    pub publication_epoch: u64,
    pub covers: facets_sync::SpaceAdmissionDocumentPublicationCoverage,
}

impl PrunedHistorySnapshot {
    pub fn newest_known(
        hint: Option<Self>,
        installed: Option<&facets_store::StructureSnapshotV2>,
    ) -> Option<Self> {
        let installed = installed.map(|snapshot| Self {
            publication_epoch: snapshot.snapshot_epoch,
            covers: facets_sync::SpaceAdmissionDocumentPublicationCoverage {
                native_relay_sequence: snapshot.native_receive_cursor,
                document_relay_sequence: snapshot.document_baseline.receive_cursor,
            },
        });
        [hint, installed]
            .into_iter()
            .flatten()
            .max_by_key(|snapshot| snapshot.covers.native_relay_sequence)
    }

    pub fn covers_native_row(&self, epoch: u64, relay_sequence: u64) -> bool {
        epoch < self.publication_epoch && relay_sequence <= self.covers.native_relay_sequence
    }

    pub fn covers_native_position(&self, relay_sequence: u64) -> bool {
        relay_sequence <= self.covers.native_relay_sequence
    }
}
