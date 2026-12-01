use crate::sync_authority_from_store;
use crate::validate_persisted_sync_keying_epoch_alignment;
use crate::RuntimeSyncConfig;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::runtime_foundation::project_document_contracts::{
    space_document_lane_id, space_document_lane_space_id,
};

use facets_authority_judge::{evaluate_replay_envelope, parse_relay_signed_header};
use facets_store::{StoreError, SYNC_OUTBOX_COMPACTION_BATCH_SIZE};
use facets_sync::EnvelopeDecryptor;
use facets_sync::{
    envelope_size, run_blocking_in_place as run_blocking_sync_phase, AsyncRelayTransport,
    DrainConfig, DrainError, DrainReport, EnsureRelayHistoryGenerationRequest,
    PublishEnvelopeRequest, RelayFailureClass, ReplayApplicationReport, ReplayApplyConfig,
    ReplayApplyError, ReplayRequest, ReplayResponse, StreamHeadRequest, SyncAuthorityState,
    SyncEnvelope, SyncProtectionProfile,
};
pub use persist_cycle_outcomes::{
    apply_recorded_sync_outbox_resolution, RecordedClaimedSyncOutbox,
    RecordedClaimedSyncOutboxResolution,
};
pub(crate) use persist_cycle_outcomes::{held_wait_kind, settled_outbox_resolution};
use std::collections::BTreeMap;

#[path = "protocol_cycle/native_sender_slot_policy.rs"]
mod native_sender_slot_policy;
pub use native_sender_slot_policy::NativeCarrierDisposition;

#[cfg(any(test, feature = "test-support"))]
pub use native_sender_slot_policy::NativeCarrierRejection;
#[path = "protocol_cycle/persist_cycle_outcomes.rs"]
mod persist_cycle_outcomes;
use super::product_sync_progress::{SyncProgressBudget, SYNC_PROGRESS_RETRY_ATTENTION_MS};

#[path = "protocol_cycle/apply_relay_replay.rs"]
mod apply_relay_replay;
#[path = "protocol_cycle/native_replay_author_proof.rs"]
mod native_replay_author_proof;
#[path = "protocol_cycle/publish_outbox.rs"]
mod publish_outbox;
#[path = "protocol_cycle/relay_history_token_check.rs"]
mod relay_history_token_check;
#[path = "protocol_cycle/run_ordered_cycle.rs"]
mod run_ordered_cycle;
pub use run_ordered_cycle::LaneExchangePlan;
#[path = "protocol_cycle/runtime_authority_diagnostics.rs"]
mod runtime_authority_diagnostics;
#[path = "protocol_cycle/schedule_retry.rs"]
mod schedule_retry;

pub(crate) use publish_outbox::{check_outbox_envelope_before_transmission, OutboxEnvelopeCheck};
pub use publish_outbox::{ClaimedOutboxEpochReauthorContext, FileTreeOperationEpochResign};
pub(crate) use relay_history_token_check::load_relay_history_token;
pub use runtime_authority_diagnostics::RuntimeSyncAuthorityGrantSource;

pub use apply_relay_replay::JoinerBootstrapControlOutcome;
pub use schedule_retry::transient_retry_delay_ms;

#[path = "protocol_cycle/courier_native_registration.rs"]
mod courier_native_registration;
pub use courier_native_registration::register_native_courier_receivers;

#[path = "protocol_cycle/runtime_sync_engine_sync_protocol_cycle_document_lane_eager_publish.rs"]
mod document_lane_eager_publish;

pub(crate) use persist_cycle_outcomes::RELAY_REPLAY_UPDATE_ORIGIN;
