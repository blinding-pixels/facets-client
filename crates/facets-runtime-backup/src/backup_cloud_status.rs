use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use crate::backup_cloud::{
    completion_from_manifest, DataBackupCloudCompletion, DataBackupCloudError,
};
use crate::{RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeStoreAccessError};
use facets_store::{
    CloudBackupGeneration, CloudBackupObservation, CLOUD_BACKUP_STATUS_FRESHNESS_MS,
};

const LISTING: &str = "cloud-backup-listing";

impl<H: BackupRuntimeHost + ?Sized> RuntimeBackup<'_, H> {
    pub fn stored_cloud_data_backup_status(
        &self,
    ) -> Result<Option<CloudBackupObservation>, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)?;
        let stored = store.load_cloud_backup_observation()?;
        if let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() {
            store.owe_cloud_backup_listing(
                now_unix_ms.saturating_sub(CLOUD_BACKUP_STATUS_FRESHNESS_MS),
                false,
            )?;
        }
        Ok(stored)
    }

    pub async fn list_cloud_data_backups(&self, now_unix_ms: u64) -> bool {
        let listed = self.try_list_cloud_data_backups(now_unix_ms).await;
        if let Err(error_class) = listed {
            self.diagnostics.record_runtime_local_failure(
                LISTING,
                RuntimeDiagnosticStage::CLOUD_BACKUP_LISTING,
                error_class,
                true,
            );
        }
        listed.is_ok()
    }

    async fn try_list_cloud_data_backups(
        &self,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeDiagnosticErrorClass> {
        let relay = |error: facets_sync::RelayClientError| {
            facets_runtime_foundation::runtime_relay_diagnostic_class(error.diagnostic_class())
        };
        let configured = self
            .host
            .configured_cloud_relay_config_with_fence()
            .await
            .map_err(|error| error.diagnostic_class())?;
        let listed = self
            .host
            .configured_relay_http_client(configured.relay_config)
            .map_err(relay)?
            .available_data_backups_async()
            .await
            .map_err(relay)?;
        self.host
            .file_cloud_session_fence_verifier(&configured.cloud_session_fence)
            .ensure_current()
            .map_err(|error| error.diagnostic_class())?;
        let newest = listed
            .newest()
            .map(completion_from_manifest)
            .transpose()
            .map_err(|DataBackupCloudError { .. }| {
                RuntimeDiagnosticErrorClass::CLOUD_BACKUP_LISTING_INVALID
            })?;
        self.save_cloud_backup_observation(newest.as_ref(), now_unix_ms)
            .map_err(|error| error.diagnostic_class())
    }

    pub(crate) fn record_cloud_backup_observation(
        &self,
        newest: Option<&DataBackupCloudCompletion>,
        checked_at_unix_ms: u64,
    ) {
        if let Err(error) = self.save_cloud_backup_observation(newest, checked_at_unix_ms) {
            self.diagnostics.record_runtime_local_failure(
                LISTING,
                RuntimeDiagnosticStage::CLOUD_BACKUP_LISTING,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
        }
    }

    fn save_cloud_backup_observation(
        &self,
        newest: Option<&DataBackupCloudCompletion>,
        checked_at_unix_ms: u64,
    ) -> Result<(), RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)?
            .save_cloud_backup_observation(&CloudBackupObservation {
                newest: newest.map(|completion| CloudBackupGeneration {
                    backup_generation: completion.backup_generation,
                    artifact_size_bytes: completion.artifact_size_bytes,
                    artifact_created_at_unix_ms: completion.artifact_created_at_unix_ms,
                }),
                checked_at_unix_ms,
            })?)
    }
}
