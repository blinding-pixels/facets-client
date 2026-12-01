use crate::{SpaceId, SyncProtectionProfile};

pub const SPACE_AUTHORITY_STREAM_ID: &str = "space-authority";
pub const SPACE_DOCUMENT_LANE_STREAM_PREFIX: &str = "space-document-lane:";
pub const SPACE_OPERATIONAL_STREAM_PREFIX: &str = "space-operational:";
pub const FILES_TREE_STREAM_PREFIX: &str = "files-tree:";
pub const LOCAL_SURFACE_STREAM_PREFIX: &str = "local-surface:";

pub fn space_document_lane_stream_id(space_id: &SpaceId) -> String {
    format!("{SPACE_DOCUMENT_LANE_STREAM_PREFIX}{space_id}")
}

pub fn space_operational_stream_id(space_id: &SpaceId) -> String {
    format!("{SPACE_OPERATIONAL_STREAM_PREFIX}{space_id}")
}

pub fn files_tree_stream_id(space_id: &SpaceId) -> String {
    format!("{FILES_TREE_STREAM_PREFIX}{space_id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncWireLane {
    Mls,
    Document,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneSequenceWindow {
    pub sender_run_ahead: u64,
    pub receiver_open_ahead: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendOrder {
    LaneSequenceOrder,
    AnyOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayNumberingGap {
    CursorStopsBelowGap,
    LaterRowsApply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetrySealing {
    SameSealedRowUntilEpochAdvances,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OlderEpochDocumentRow {
    Accepted,
    Refused,
}

impl SyncWireLane {
    pub const ALL: [Self; 2] = [Self::Mls, Self::Document];

    pub const MLS_LANE_SEQUENCE_WINDOW: LaneSequenceWindow = LaneSequenceWindow {
        sender_run_ahead: 8,
        receiver_open_ahead: 8,
    };

    pub fn of_profile(profile: SyncProtectionProfile) -> Self {
        match profile {
            SyncProtectionProfile::OpenMlsPrivateMessage => Self::Mls,
            SyncProtectionProfile::SpaceDocumentEpoch => Self::Document,
        }
    }

    pub fn profile(self) -> SyncProtectionProfile {
        match self {
            Self::Mls => SyncProtectionProfile::OpenMlsPrivateMessage,
            Self::Document => SyncProtectionProfile::SpaceDocumentEpoch,
        }
    }

    pub fn of_stream_id(stream_id: &str) -> Option<Self> {
        if stream_id == SPACE_AUTHORITY_STREAM_ID {
            return Some(Self::Mls);
        }
        stream_id
            .strip_prefix(SPACE_DOCUMENT_LANE_STREAM_PREFIX)
            .filter(|space_id| !space_id.is_empty())
            .map(|_| Self::Document)
    }

    pub fn stream_id(self, space_id: &SpaceId) -> String {
        match self {
            Self::Mls => SPACE_AUTHORITY_STREAM_ID.to_string(),
            Self::Document => space_document_lane_stream_id(space_id),
        }
    }

    pub fn lane_sequence_window(self) -> Option<LaneSequenceWindow> {
        match self {
            Self::Mls => Some(Self::MLS_LANE_SEQUENCE_WINDOW),
            Self::Document => None,
        }
    }

    pub fn send_order(self) -> SendOrder {
        match self {
            Self::Mls => SendOrder::LaneSequenceOrder,
            Self::Document => SendOrder::AnyOrder,
        }
    }

    pub fn relay_numbering_gap(self) -> RelayNumberingGap {
        match self {
            Self::Mls => RelayNumberingGap::CursorStopsBelowGap,
            Self::Document => RelayNumberingGap::LaterRowsApply,
        }
    }

    pub fn retry_sealing(self) -> RetrySealing {
        match self {
            Self::Mls | Self::Document => RetrySealing::SameSealedRowUntilEpochAdvances,
        }
    }

    pub fn older_epoch_document_row(epoch_frontier_retained: bool) -> OlderEpochDocumentRow {
        if epoch_frontier_retained {
            OlderEpochDocumentRow::Accepted
        } else {
            OlderEpochDocumentRow::Refused
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncStreamKind {
    Structure,
    Operational,
    FilesTree,
    SpaceSurface,
    ProjectDocument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStreamClassification {
    Kind(SyncStreamKind),
    LocalSurfaceNeedsBinding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPrerequisite {
    EarlierMembershipControlRowsInSpace,
    EarlierFilesTreeRowsInSpace,
    ProjectAndBindingAnnouncement,
}

impl SyncStreamKind {
    pub const ALL: [Self; 5] = [
        Self::Structure,
        Self::Operational,
        Self::FilesTree,
        Self::SpaceSurface,
        Self::ProjectDocument,
    ];

    pub fn classify(stream_id: &str) -> Option<SyncStreamClassification> {
        if stream_id == SPACE_AUTHORITY_STREAM_ID {
            return Some(SyncStreamClassification::Kind(Self::Structure));
        }
        let named = [
            (SPACE_OPERATIONAL_STREAM_PREFIX, Self::Operational),
            (FILES_TREE_STREAM_PREFIX, Self::FilesTree),
        ];
        for (prefix, kind) in named {
            if stream_id
                .strip_prefix(prefix)
                .is_some_and(|space_id| !space_id.is_empty())
            {
                return Some(SyncStreamClassification::Kind(kind));
            }
        }
        stream_id
            .strip_prefix(LOCAL_SURFACE_STREAM_PREFIX)
            .filter(|rest| !rest.is_empty())
            .map(|_| SyncStreamClassification::LocalSurfaceNeedsBinding)
    }

    pub fn of_local_surface(binding_names_a_project: bool) -> Self {
        if binding_names_a_project {
            Self::ProjectDocument
        } else {
            Self::SpaceSurface
        }
    }

    pub fn wire_lane(self) -> SyncWireLane {
        match self {
            Self::Structure | Self::Operational | Self::FilesTree | Self::SpaceSurface => {
                SyncWireLane::Mls
            }
            Self::ProjectDocument => SyncWireLane::Document,
        }
    }

    pub fn holds_reconstructable_history(self) -> bool {
        match self {
            Self::Operational => true,
            Self::Structure | Self::FilesTree | Self::SpaceSurface | Self::ProjectDocument => false,
        }
    }

    pub fn row_waits_for(self) -> &'static [RowPrerequisite] {
        match self {
            Self::Structure | Self::Operational | Self::SpaceSurface => {
                &[RowPrerequisite::EarlierMembershipControlRowsInSpace]
            }
            Self::FilesTree => &[
                RowPrerequisite::EarlierMembershipControlRowsInSpace,
                RowPrerequisite::EarlierFilesTreeRowsInSpace,
            ],
            Self::ProjectDocument => &[
                RowPrerequisite::EarlierMembershipControlRowsInSpace,
                RowPrerequisite::ProjectAndBindingAnnouncement,
            ],
        }
    }
}
