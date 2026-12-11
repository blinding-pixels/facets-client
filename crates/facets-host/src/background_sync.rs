use crate::CommandHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackgroundSyncOutcome {
    NewData,
    NoData,
    Failed,
    DataClosed,
}

pub async fn background_sync(
    host: &impl CommandHost,
    within: std::time::Duration,
) -> BackgroundSyncOutcome {
    let runtime = host.runtime();
    let outcome = if !data_open(host).await {
        BackgroundSyncOutcome::DataClosed
    } else {
        match runtime
            .sync_service_host()
            .sync_one_round_within(within)
            .await
        {
            None => BackgroundSyncOutcome::Failed,
            Some(round) if round.failed => BackgroundSyncOutcome::Failed,
            Some(round) if round.changed => BackgroundSyncOutcome::NewData,
            Some(_) => BackgroundSyncOutcome::NoData,
        }
    };
    runtime.settle_push_registration().await;
    outcome
}

fn sync_can_run_on_leave(phase: facets_runtime::RuntimeSyncServicePhase) -> bool {
    matches!(
        phase,
        facets_runtime::RuntimeSyncServicePhase::Online
            | facets_runtime::RuntimeSyncServicePhase::Connecting
            | facets_runtime::RuntimeSyncServicePhase::Backoff
            | facets_runtime::RuntimeSyncServicePhase::Error
    )
}

pub async fn app_leaving(
    host: &impl CommandHost,
    within: std::time::Duration,
) -> BackgroundSyncOutcome {
    let runtime = host.runtime();
    if !runtime.main_store_is_open() {
        return BackgroundSyncOutcome::DataClosed;
    }
    let sync_host = runtime.sync_service_host();
    let mut foreground = sync_host.subscribe_foreground_generation();
    let start_generation = *foreground.borrow();
    let status = runtime.sync_service_status();
    let needs_flush = status.sync_work_active || runtime.has_unsent_retryable_work();
    let outcome = if sync_can_run_on_leave(status.phase) && needs_flush {
        tokio::select! {
            biased;
            _ = foreground.changed() => return BackgroundSyncOutcome::NoData,
            round = sync_host.sync_one_round_within(within) => match round {
                None => BackgroundSyncOutcome::Failed,
                Some(round) if round.failed => BackgroundSyncOutcome::Failed,
                Some(round) if round.changed => BackgroundSyncOutcome::NewData,
                Some(_) => BackgroundSyncOutcome::NoData,
            }
        }
    } else {
        BackgroundSyncOutcome::NoData
    };
    tokio::select! {
        biased;
        _ = foreground.changed() => return outcome,
        _ = runtime.settle_push_registration() => {}
    }
    if *foreground.borrow() == start_generation {
        let _ = runtime.disconnect_live_sync_session();
    }
    outcome
}

pub fn app_returned(host: &impl CommandHost) {
    let runtime = host.runtime();
    runtime.sync_service_host().note_foreground_returned();
    let _ = runtime.disconnect_live_sync_session();
    runtime.sync_service_host().request_sync();
}

pub async fn register_for_pushes(
    host: &impl CommandHost,
    apns_token: String,
    development: bool,
) -> bool {
    let environment = if development {
        facets_sync::relay::transport::push_wake::ApnsEnvironment::Development
    } else {
        facets_sync::relay::transport::push_wake::ApnsEnvironment::Production
    };
    host.runtime()
        .register_push_token(apns_token, environment)
        .await
}

pub(crate) async fn data_open(host: &impl CommandHost) -> bool {
    host.runtime().main_store_is_open()
        || crate::run_runtime(host, |runtime| runtime.open_data_behind_presentation_lock())
            .await
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use facets_runtime::{RuntimeSyncServicePhase, SyncServiceHost};

    #[test]
    fn sync_can_run_on_leave_only_when_relay_session_is_runnable() {
        for runnable in [
            RuntimeSyncServicePhase::Online,
            RuntimeSyncServicePhase::Connecting,
            RuntimeSyncServicePhase::Backoff,
            RuntimeSyncServicePhase::Error,
        ] {
            assert!(
                sync_can_run_on_leave(runnable),
                "{runnable:?} must be flushable on leave"
            );
        }
        for skipped in [
            RuntimeSyncServicePhase::Disabled,
            RuntimeSyncServicePhase::LocalOnly,
            RuntimeSyncServicePhase::WaitingForUnlock,
            RuntimeSyncServicePhase::WaitingForAccount,
            RuntimeSyncServicePhase::WaitingForVerification,
            RuntimeSyncServicePhase::WaitingForGrant,
            RuntimeSyncServicePhase::WaitingForRuntimeMaterial,
            RuntimeSyncServicePhase::WaitingForRelay,
            RuntimeSyncServicePhase::Paused,
            RuntimeSyncServicePhase::Stopped,
            RuntimeSyncServicePhase::UpdateRequired,
        ] {
            assert!(
                !sync_can_run_on_leave(skipped),
                "{skipped:?} must skip network wait on leave"
            );
        }
    }

    #[tokio::test]
    async fn foreground_return_wakes_leave_waiters_and_advances_generation() {
        let host = SyncServiceHost::default();
        let mut generation = host.subscribe_foreground_generation();
        let before = *generation.borrow();
        let waiter = tokio::spawn(async move {
            generation
                .changed()
                .await
                .expect("foreground watch stays open");
            *generation.borrow()
        });
        host.note_foreground_returned();
        let after = waiter
            .await
            .expect("waiter completes when foreground returns");
        assert_eq!(after, before.wrapping_add(1));
    }
}
