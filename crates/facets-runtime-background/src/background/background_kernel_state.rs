use std::collections::{BTreeSet, VecDeque};

use super::types::{
    BackgroundContinuityState, BackgroundPlatformAction, BackgroundServiceSnapshot,
};

#[derive(Default)]
pub(super) struct BackgroundKernelState {
    pub(super) attached_windows: BTreeSet<String>,
    pub(super) window_session_seen: bool,
    pub(super) reminder_scheduler_active: bool,
    pub(super) notification_router_active: bool,
    pub(super) notifications_blocked: bool,
    pub(super) restart_reconciled: bool,
    pub(super) home_read_model_dirty: bool,
    pub(super) retracted_space_ids: BTreeSet<facets_sync::SpaceId>,
    pub(super) pending_actions: VecDeque<BackgroundPlatformAction>,
}

impl BackgroundKernelState {
    pub(super) fn services_snapshot(
        &self,
        sync: BackgroundContinuityState,
        runtime_authority_live: bool,
    ) -> BackgroundServiceSnapshot {
        BackgroundServiceSnapshot {
            sync,
            reminder_scheduler: if self.reminder_scheduler_active {
                if runtime_authority_live {
                    BackgroundContinuityState::Ready
                } else {
                    BackgroundContinuityState::Denied
                }
            } else {
                BackgroundContinuityState::Inactive
            },
            notification_router: if self.notification_router_active {
                if runtime_authority_live {
                    BackgroundContinuityState::Ready
                } else {
                    BackgroundContinuityState::Denied
                }
            } else {
                BackgroundContinuityState::Inactive
            },
        }
    }
}
