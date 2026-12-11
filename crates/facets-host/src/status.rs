use crate::CommandHost;

pub fn facets_backend_status(host: &impl CommandHost) -> facets_ipc::BackendStatusDto {
    facets_ipc::status_from_runtime(host.runtime())
}

pub fn facets_background_status(host: &impl CommandHost) -> facets_ipc::BackgroundStatusDto {
    facets_ipc::background_status_from_runtime(host.runtime())
}

pub fn facets_sync_status(host: &impl CommandHost) -> facets_ipc::SyncStatusDto {
    facets_ipc::sync_status_from_runtime(host.runtime())
}

pub fn facets_sync_activity(host: &impl CommandHost) -> facets_ipc::SyncActivityDto {
    facets_ipc::sync_activity_from_runtime(host.runtime())
}

pub fn facets_relay_status(host: &impl CommandHost) -> facets_ipc::RelayReadinessDto {
    facets_ipc::relay_status_from_runtime(host.runtime())
}

pub fn facets_app_runtime_snapshot_query(
    host: &impl CommandHost,
) -> facets_ipc::AppRuntimeSnapshotDto {
    facets_ipc::query_app_runtime_snapshot(host.runtime())
}

pub fn facets_app_runtime_generation_query(_host: &impl CommandHost) -> u64 {
    facets_ipc::current_app_runtime_generation()
}

pub fn query_upcoming_reminders(
    host: &impl CommandHost,
    device_time_zone: &str,
    device_twenty_four_hour: bool,
) -> Result<facets_ipc::QueryUpcomingRemindersResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_upcoming_reminders(host.runtime(), device_time_zone, device_twenty_four_hour)
}
