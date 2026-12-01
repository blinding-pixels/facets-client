use facets_crypto::OpenMlsPersistedEpoch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeReceiveLaneBaseline {
    pub author_device_id: String,
    pub contiguous_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeReceiveCoordinates {
    pub epoch: u64,
    pub author_device_id: String,
    pub lane_sequence: u64,
    pub body_identity: String,
    pub safe_cursor_sequence: Option<u64>,
}

#[derive(PartialEq, Eq)]
pub struct ReceivedMlsApplicationState {
    pub expected_epoch: OpenMlsPersistedEpoch,
    pub updated_epoch: OpenMlsPersistedEpoch,
    pub authority_epoch: u64,
    pub relay_sequence: u64,
    pub logical_stream_id: String,
    pub logical_kind: facets_crypto::EnvelopeKind,
    pub native_receive: Option<NativeReceiveCoordinates>,
}

impl std::fmt::Debug for ReceivedMlsApplicationState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReceivedMlsApplicationState")
            .field("scope_id", &self.expected_epoch.scope_id)
            .field("stream_id", &self.expected_epoch.stream_id)
            .field("group_epoch", &self.expected_epoch.epoch)
            .field("authority_epoch", &self.authority_epoch)
            .field("relay_sequence", &self.relay_sequence)
            .field("logical_stream_id", &self.logical_stream_id)
            .field("logical_kind", &self.logical_kind)
            .field("native_receive", &self.native_receive)
            .field("group_state", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceivedMlsApplicationOutcome {
    Applied,
    CursorAdvanced,
    GroupStateAdvanced,
    AwaitingDependency(crate::ReceiptDependency),
}
