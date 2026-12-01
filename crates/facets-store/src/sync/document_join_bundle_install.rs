#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinBundleEntryStream {
    Structure,
    Operational,
    FilesTree,
    Document,
}

impl JoinBundleEntryStream {
    pub fn of(space_id: &facets_sync::SpaceId, stream_id: &str) -> Option<Self> {
        if stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID {
            return Some(Self::Structure);
        }
        if stream_id == crate::space_operational_stream_id(space_id) {
            return Some(Self::Operational);
        }
        if stream_id == facets_sync::files_tree_stream_id(space_id) {
            return Some(Self::FilesTree);
        }
        stream_id
            .strip_prefix("local-surface:")
            .and_then(|rest| rest.split_once(':'))
            .filter(|(stream_space_id, suffix)| {
                *stream_space_id == space_id.as_str() && !suffix.trim().is_empty()
            })
            .map(|_| Self::Document)
    }

    pub fn space_entry_stream_ids(space_id: &facets_sync::SpaceId) -> [String; 3] {
        [
            facets_sync::SPACE_AUTHORITY_STREAM_ID.to_string(),
            crate::space_operational_stream_id(space_id),
            facets_sync::files_tree_stream_id(space_id),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentJoinInstall {
    pub space_id: facets_sync::SpaceId,
    pub admission_epoch: u64,
    pub recorded_at_unix_ms: u64,
    pub next_attempt_unix_ms: u64,
    pub arriving_document_ids: Vec<String>,
    pub pending_entry_ids: Vec<String>,
    pub installed_document_count: u64,
}

impl DocumentJoinInstall {
    pub fn structure_pending(&self) -> bool {
        self.pending_entry_ids
            .iter()
            .any(|stream_id| stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID)
    }

    pub fn joins_space_first_held_at(&self, grant_epoch: u64) -> bool {
        self.admission_epoch <= grant_epoch
    }

    pub fn space_entries_pending(&self) -> bool {
        self.pending_entry_ids.iter().any(|stream_id| {
            JoinBundleEntryStream::of(&self.space_id, stream_id)
                != Some(JoinBundleEntryStream::Document)
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct JoinBundleEntrySettlement {
    pub space_id: facets_sync::SpaceId,
    pub target_epoch: u64,
    pub bundle_id: [u8; 32],
    pub stream_id: String,
}

impl std::fmt::Debug for JoinBundleEntrySettlement {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JoinBundleEntrySettlement")
            .field("space_id", &self.space_id)
            .field("target_epoch", &self.target_epoch)
            .field("stream_id", &self.stream_id)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceDocumentJoinProgress {
    pub admission_epoch: u64,
    pub installed_document_count: u64,
    pub total_document_count: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentJoinBundleStagedPart {
    pub relay_part_sha256: [u8; 32],
    pub bundle_id: [u8; 32],
    pub part_index: u64,
    pub part_count: u64,
    pub encoded_part: Vec<u8>,
}

impl std::fmt::Debug for DocumentJoinBundleStagedPart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentJoinBundleStagedPart")
            .field("part_index", &self.part_index)
            .field("part_count", &self.part_count)
            .field("encoded_part", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentJoinBundleFetchedPart {
    Verified(DocumentJoinBundleStagedPart),
    Refused { relay_part_sha256: [u8; 32] },
}

#[derive(Clone, PartialEq, Eq)]
pub struct CompleteDocumentJoinBundle {
    pub bundle_id: [u8; 32],
    pub encoded_parts: Vec<Vec<u8>>,
}

impl std::fmt::Debug for CompleteDocumentJoinBundle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CompleteDocumentJoinBundle")
            .field("part_count", &self.encoded_parts.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentJoinBundleInstall {
    pub space_id: facets_sync::SpaceId,
    pub target_epoch: u64,
    pub bundle_id: [u8; 32],
    pub document_id: String,
    pub full_state: Vec<u8>,
}

impl std::fmt::Debug for DocumentJoinBundleInstall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentJoinBundleInstall")
            .field("space_id", &self.space_id)
            .field("target_epoch", &self.target_epoch)
            .field("full_state", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentJoinBundleRefusal {
    AdmissionEpochMismatch,
    FullStateInvalid {
        cause: Option<crate::StructureSnapshotV2CodecError>,
    },
    StreamOutsideSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentJoinBundleInstallOutcome {
    Installed,
    NotArriving,
    AwaitingStructure,
    Refused(DocumentJoinBundleRefusal),
}
