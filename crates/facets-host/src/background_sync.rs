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

pub fn app_returned(host: &impl CommandHost) {
    let runtime = host.runtime();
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
