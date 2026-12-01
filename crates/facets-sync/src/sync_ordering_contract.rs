use serde::Serialize;

use crate::{
    OlderEpochDocumentRow, RelayNumberingGap, RetrySealing, RowPrerequisite, SendOrder, SpaceId,
    SyncStreamKind, SyncWireLane,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleContract {
    pub title: &'static str,
    pub source: &'static str,
    pub owner_files: Vec<&'static str>,
    pub rules: Vec<ContractRule>,
    pub internal_details: Vec<InternalDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractRule {
    pub id: &'static str,
    pub rule: &'static str,
    pub status: RuleStatus,
    pub rulings: Vec<Ruling>,
    pub table: RuleTable,
    pub enforced_through: Vec<&'static str>,
    pub restated_at: Vec<CodeSite>,
    pub proofs: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RuleStatus {
    Official,
    Pending { reason: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ruling {
    pub by: &'static str,
    pub dates: &'static str,
    pub ruling: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleTable {
    pub columns: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeSite {
    pub path: &'static str,
    pub function: &'static str,
    pub moves_in: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternalDetail {
    pub id: &'static str,
    pub detail: &'static str,
    pub path: &'static str,
    pub function: &'static str,
}

const OWNER: &str = "owner";
const SYNC_OUTBOX_SQL: &str = "crates/facets-store/src/sync/sync_outbox_sql.rs";
const NATIVE_REPLAY: &str =
    "crates/facets-runtime-sync-orchestration/src/sync/protocol_cycle/apply_relay_replay.rs";
const DOCUMENT_REPLAY: &str = "crates/facets-runtime-project-documents/src/project_documents/project_document_lane_replay_apply.rs";
const PUBLISH_OUTBOX: &str =
    "crates/facets-runtime-sync-orchestration/src/sync/protocol_cycle/publish_outbox.rs";
const STEP_RELAY: &str = "step 3 (relay)";
const STEP_STORE_OUTBOX: &str = "step 5 (outbox and lane state)";
const STEP_STORE: &str = "step 4 (store)";
const STEP_RUNTIME: &str = "step 6 (runtime)";

fn lane_name(lane: SyncWireLane) -> String {
    match lane {
        SyncWireLane::Mls => "MLS".to_string(),
        SyncWireLane::Document => "Document".to_string(),
    }
}

fn kind_name(kind: SyncStreamKind) -> String {
    match kind {
        SyncStreamKind::Structure => "Structure (space-authority)",
        SyncStreamKind::Operational => "Operational (space-operational:)",
        SyncStreamKind::FilesTree => "Files tree (files-tree:)",
        SyncStreamKind::SpaceSurface => "Space surface (local-surface:, bound to no Project)",
        SyncStreamKind::ProjectDocument => "Project document (local-surface:, bound to a Project)",
    }
    .to_string()
}

fn yes_no(value: bool) -> String {
    if value { "yes" } else { "no" }.to_string()
}

fn lane_bound(bound: Option<u64>) -> String {
    bound.map_or_else(|| "no bound".to_string(), |bound| bound.to_string())
}

fn send_order_plain(order: SendOrder) -> String {
    match order {
        SendOrder::LaneSequenceOrder => {
            "in lane order: each row takes its author's next number in the epoch"
        }
        SendOrder::AnyOrder => "in any order; several may be in flight",
    }
    .to_string()
}

fn relay_gap_plain(gap: RelayNumberingGap) -> String {
    match gap {
        RelayNumberingGap::CursorStopsBelowGap => {
            "the read position stops below the gap until the missing rows arrive"
        }
        RelayNumberingGap::LaterRowsApply => {
            "later rows still apply; the gap is noted and pulled again"
        }
    }
    .to_string()
}

fn retry_plain(retry: RetrySealing) -> String {
    match retry {
        RetrySealing::SameSealedRowUntilEpochAdvances => {
            "the same sealed row is sent again; only a newer epoch seals it again"
        }
    }
    .to_string()
}

fn older_epoch_plain(row: OlderEpochDocumentRow) -> String {
    match row {
        OlderEpochDocumentRow::Accepted => "accepted",
        OlderEpochDocumentRow::Refused => "refused (document lane epoch superseded)",
    }
    .to_string()
}

fn lane_rows(cells: impl Fn(SyncWireLane) -> Vec<String>) -> Vec<Vec<String>> {
    SyncWireLane::ALL
        .into_iter()
        .map(|lane| {
            let mut row = vec![lane_name(lane)];
            row.extend(cells(lane));
            row
        })
        .collect()
}

fn kind_rows(cells: impl Fn(SyncStreamKind) -> Vec<String>) -> Vec<Vec<String>> {
    SyncStreamKind::ALL
        .into_iter()
        .map(|kind| {
            let mut row = vec![kind_name(kind)];
            row.extend(cells(kind));
            row
        })
        .collect()
}

fn waits_for(kind: SyncStreamKind, prerequisite: RowPrerequisite) -> String {
    yes_no(kind.row_waits_for().contains(&prerequisite))
}

pub fn render_sync_ordering_contract_json() -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&sync_ordering_contract())
}

pub fn sync_ordering_contract() -> RuleContract {
    let space_placeholder = SpaceId::from("<spaceId>");
    RuleContract {
        title: "Sync ordering",
        source: "crates/facets-sync/src/sync_ordering_contract.rs",
        owner_files: vec![
            "crates/facets-sync/src/sync_stream.rs",
            "crates/facets-sync/src/sync_ordering_contract.rs",
        ],
        rules: vec![
            ContractRule {
                id: "relay-streams",
                rule: "Each Space has exactly two relay streams, and each carries exactly one protection.",
                status: RuleStatus::Official,
                rulings: vec![Ruling {
                    by: OWNER,
                    dates: "2026-11-10",
                    ruling: "Each Space has two streams on the relay: the MLS stream and the document stream.",
                }],
                table: RuleTable {
                    columns: vec!["Stream", "Relay stream id", "Protection"],
                    rows: lane_rows(|lane| {
                        vec![
                            lane.stream_id(&space_placeholder),
                            lane.profile().as_str().to_string(),
                        ]
                    }),
                },
                enforced_through: vec!["SyncWireLane::of_stream_id"],
                restated_at: vec![
                    CodeSite {
                        path: "apps/facets-relay/src/mls_artifacts.rs",
                        function: "new",
                        moves_in: STEP_RELAY,
                    },
                    CodeSite {
                        path: "apps/facets-relay/src/control_plane/repository/membership/freeze.rs",
                        function: "to_heads",
                        moves_in: STEP_RELAY,
                    },
                ],
                proofs: vec![],
            },
            ContractRule {
                id: "lane-sequence-window",
                rule: "On a stream with a ratchet, a sender runs ahead and a receiver opens ahead by at most a fixed number of lane positions, so the ratchet window is never exceeded.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-09-21",
                        ruling: "The MLS lane carries the ratchet. Each message's key derives from the one before it and old keys are deleted on purpose. There is no random access.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-09-21",
                        ruling: "The receiver keeps secrets for a short window behind the highest message it has opened. A message that falls outside that window is lost for good. That hole is permanent by design, not a bug.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-10-21",
                        ruling: "Facets bounds how far a sender runs ahead and how far a receiver opens ahead, in lane sequence, so the ratchet window is never exceeded.",
                    },
                ],
                table: RuleTable {
                    columns: vec![
                        "Stream",
                        "Sender runs ahead at most (lane positions)",
                        "Receiver opens ahead at most (lane positions)",
                    ],
                    rows: lane_rows(|lane| {
                        let window = lane.lane_sequence_window();
                        vec![
                            lane_bound(window.map(|window| window.sender_run_ahead)),
                            lane_bound(window.map(|window| window.receiver_open_ahead)),
                        ]
                    }),
                },
                enforced_through: vec![
                    "SyncWireLane::lane_sequence_window",
                    "SyncWireLane::MLS_LANE_SEQUENCE_WINDOW",
                ],
                restated_at: vec![],
                proofs: vec![],
            },
            ContractRule {
                id: "send-order",
                rule: "Rows on the MLS stream go out in lane order; rows on the document stream may go out in any order.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-09-21",
                        ruling: "The document lane's keys derive from the epoch and its content is a CRDT, so updates may arrive in any order and converge, as long as the key is current.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "There are two message streams, the MLS stream and the document stream. The document stream may be delivered out of order; the order does not matter.",
                    },
                ],
                table: RuleTable {
                    columns: vec!["Stream", "Rows go out"],
                    rows: lane_rows(|lane| vec![send_order_plain(lane.send_order())]),
                },
                enforced_through: vec!["SyncWireLane::send_order"],
                restated_at: vec![CodeSite {
                    path: "crates/facets-store/src/sync/sync_lane_state_sql.rs",
                    function: "next_lane_sequence_from_connection",
                    moves_in: STEP_STORE_OUTBOX,
                }],
                proofs: vec![],
            },
            ContractRule {
                id: "relay-numbering-gap",
                rule: "A gap in relay numbering holds back reading only on the MLS stream.",
                status: RuleStatus::Official,
                rulings: vec![Ruling {
                    by: OWNER,
                    dates: "2026-11-10",
                    ruling: "A gap in relay numbering matters only on the MLS stream.",
                }],
                table: RuleTable {
                    columns: vec!["Stream", "When relay numbering has a gap"],
                    rows: lane_rows(|lane| vec![relay_gap_plain(lane.relay_numbering_gap())]),
                },
                enforced_through: vec!["SyncWireLane::relay_numbering_gap"],
                restated_at: vec![
                    CodeSite {
                        path: NATIVE_REPLAY,
                        function: "first_withheld_relay_sequence",
                        moves_in: STEP_RUNTIME,
                    },
                    CodeSite {
                        path: DOCUMENT_REPLAY,
                        function: "replay_document_lane_for_generation_async",
                        moves_in: STEP_RUNTIME,
                    },
                ],
                proofs: vec!["PS-S6-withheld-rows-skipped"],
            },
            ContractRule {
                id: "retry-sealing",
                rule: "On both streams a row that goes out again is the same sealed row; a row is sealed again only under a newer epoch.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-10-16 and 2026-10-21",
                        ruling: "Nothing is re-encrypted inside an epoch. A row that must go out again goes out under a newer epoch. Burning a ratchet step on a retry is a defect.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "On both streams a retry resends the same sealed row and never encrypts it a second time inside its epoch, as long as MLS ordering is honoured.",
                    },
                ],
                table: RuleTable {
                    columns: vec!["Stream", "Trying again"],
                    rows: lane_rows(|lane| vec![retry_plain(lane.retry_sealing())]),
                },
                enforced_through: vec!["SyncWireLane::retry_sealing"],
                restated_at: vec![
                    CodeSite {
                        path: PUBLISH_OUTBOX,
                        function: "outbox_row_sealed_for_older_epoch",
                        moves_in: STEP_RUNTIME,
                    },
                    CodeSite {
                        path: PUBLISH_OUTBOX,
                        function: "drain_sync_outbox_detached_generation_async",
                        moves_in: STEP_RUNTIME,
                    },
                ],
                proofs: vec![],
            },
            ContractRule {
                id: "membership-control-first",
                rule: "No row of a Space leaves the device while an earlier membership control row of that Space is still unsent from it, on either stream.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "A membership control message waits for the one before it.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "Every edit from a device in a Space waits behind that device's unsent membership message, on both streams, and this is part of the contract.",
                    },
                ],
                table: RuleTable {
                    columns: vec!["Stream", "Waits for earlier unsent membership control rows"],
                    rows: kind_rows(|kind| {
                        vec![waits_for(
                            kind,
                            RowPrerequisite::EarlierMembershipControlRowsInSpace,
                        )]
                    }),
                },
                enforced_through: vec!["SyncStreamKind::row_waits_for"],
                restated_at: vec![CodeSite {
                    path: SYNC_OUTBOX_SQL,
                    function: "control_predecessor_unresolved",
                    moves_in: STEP_STORE_OUTBOX,
                }],
                proofs: vec![],
            },
            ContractRule {
                id: "document-waits-for-project",
                rule: "A Project document row waits for its Project: it is not sent before its Project and its binding announcement, and a received one whose Project has not arrived is held.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-09-21",
                        ruling: "A document row whose Project has not arrived waits for it.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "A Project is sent before any document inside it.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-11",
                        ruling: "A received binding whose Project has not arrived is parked: it is judged once under its own epoch, its receipt keeps the binding and the read position moves on. It is applied in the same step that brings its Project, dropped when the installed starting copy already covers it, and cancelled by a later removal of the same binding.",
                    },
                ],
                table: RuleTable {
                    columns: vec!["Stream", "Waits for its Project and binding announcement"],
                    rows: kind_rows(|kind| {
                        vec![waits_for(
                            kind,
                            RowPrerequisite::ProjectAndBindingAnnouncement,
                        )]
                    }),
                },
                enforced_through: vec!["SyncStreamKind::row_waits_for"],
                restated_at: vec![
                    CodeSite {
                        path: SYNC_OUTBOX_SQL,
                        function: "unsent_project_structure",
                        moves_in: STEP_STORE_OUTBOX,
                    },
                    CodeSite {
                        path: "crates/facets-store/src/sync/document_lane_receive_sql.rs",
                        function: "local_document_route_in_transaction",
                        moves_in: STEP_STORE,
                    },
                    CodeSite {
                        path: "crates/facets-store/src/sync/surface_binding_composition.rs",
                        function: "commit_received_mls_surface_binding_announcement_to_connection",
                        moves_in: STEP_STORE,
                    },
                ],
                proofs: vec![
                    "SL-announce-order-bypass-pending-announcement",
                    "SC-joiner-parked-binding",
                ],
            },
            ContractRule {
                id: "files-tree-order",
                rule: "A files-tree row is not sent before the earlier files-tree rows of its Space.",
                status: RuleStatus::Pending {
                    reason: "Ruled official on 2026-11-10 once re-checked against what landed. The outbox holds a files-tree row behind earlier unsent files-tree rows, but file-tree commits pass no expected relay position, so the store's sequence check never fires for them. Issue #1132 turns that check on; this rule is written down as official when it lands.",
                },
                rulings: vec![Ruling {
                    by: OWNER,
                    dates: "2026-11-10",
                    ruling: "The files-tree ordering rule becomes official once it is re-checked against what landed.",
                }],
                table: RuleTable {
                    columns: vec!["Stream", "Waits for earlier unsent files-tree rows"],
                    rows: kind_rows(|kind| {
                        vec![waits_for(
                            kind,
                            RowPrerequisite::EarlierFilesTreeRowsInSpace,
                        )]
                    }),
                },
                enforced_through: vec!["SyncStreamKind::row_waits_for"],
                restated_at: vec![
                    CodeSite {
                        path: SYNC_OUTBOX_SQL,
                        function: "candidate_files_tree_predecessor_unacknowledged",
                        moves_in: STEP_STORE_OUTBOX,
                    },
                    CodeSite {
                        path: "crates/facets-runtime-file-workflows/src/files/tree_sync_transport.rs",
                        function: "prepare_file_tree_operation_publish",
                        moves_in: "issue #1132",
                    },
                ],
                proofs: vec![],
            },
            ContractRule {
                id: "reconstructable-history",
                rule: "Operational traffic can always be rebuilt from the other streams, so losing it is not fatal.",
                status: RuleStatus::Official,
                rulings: vec![Ruling {
                    by: OWNER,
                    dates: "2026-11-10",
                    ruling: "Operational traffic can always be rebuilt from the other streams, so losing it is not fatal.",
                }],
                table: RuleTable {
                    columns: vec!["Stream", "History can be rebuilt"],
                    rows: kind_rows(|kind| vec![yes_no(kind.holds_reconstructable_history())]),
                },
                enforced_through: vec!["SyncStreamKind::holds_reconstructable_history"],
                restated_at: vec![],
                proofs: vec![],
            },
            ContractRule {
                id: "older-epoch-document-rows",
                rule: "A received document row from an epoch older than the device's accepted epoch is accepted only while the device still holds that epoch's frontier.",
                status: RuleStatus::Official,
                rulings: vec![
                    Ruling {
                        by: OWNER,
                        dates: "2026-10-10, 2026-10-14 and 2026-10-15",
                        ruling: "A new member is admitted at once; each document's compacted baseline is sealed under the epoch the member is admitted into and delivered after the join. Rows from a superseded epoch are refused.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-10",
                        ruling: "What this contract says about older-epoch document rows is what the code does, proven by a check.",
                    },
                    Ruling {
                        by: OWNER,
                        dates: "2026-11-11",
                        ruling: "Each document's compacted baseline is sealed under the publisher's current epoch, never one older than the epoch the member is admitted into.",
                    },
                ],
                table: RuleTable {
                    columns: vec![
                        "Device still holds the frontier of the row's epoch",
                        "Older-epoch document row",
                    ],
                    rows: [true, false]
                        .into_iter()
                        .map(|retained| {
                            vec![
                                yes_no(retained),
                                older_epoch_plain(SyncWireLane::older_epoch_document_row(retained)),
                            ]
                        })
                        .collect(),
                },
                enforced_through: vec!["SyncWireLane::older_epoch_document_row"],
                restated_at: vec![],
                proofs: vec![],
            },
        ],
        internal_details: vec![
            InternalDetail {
                id: "document-claim-per-author",
                detail: "One document row per author device is in flight at a time.",
                path: SYNC_OUTBOX_SQL,
                function: "outbox_row_claimable",
            },
            InternalDetail {
                id: "outbox-retention-per-profile",
                detail: "Acknowledged outbox rows are pruned by the document cursor on the document stream and by stream authority on the MLS stream.",
                path: SYNC_OUTBOX_SQL,
                function: "prune_settled_sync_outbox_rows_from_connection",
            },
            InternalDetail {
                id: "multipart-document-rows",
                detail: "Only document rows are split into parts.",
                path: "crates/facets-store/src/validation.rs",
                function: "validate_new_document_sync_outbox_item",
            },
            InternalDetail {
                id: "join-bundle-entries",
                detail: "A join bundle carries the four Space entry streams plus one entry per document.",
                path: "crates/facets-store/src/sync/document_join_bundle_install.rs",
                function: "space_entry_stream_ids",
            },
            InternalDetail {
                id: "generation-epoch",
                detail: "Lane state is keyed by the envelope epoch on the MLS stream and by zero on the document stream.",
                path: "crates/facets-store/src/sync/sync_lane_state_sql.rs",
                function: "validate_generation_epoch",
            },
        ],
    }
}
