use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use facets_runtime_foundation::{
    SpaceSyncStep, SyncProgressExecutorHandoff, SyncProgressTransportProvider,
};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub async fn upload_invite_without_active_space_grant<P>(
        &self,
        now_unix_ms: u64,
        transport_provider: &P,
    ) -> Option<SpaceSyncStep>
    where
        P: SyncProgressTransportProvider,
    {
        let observed = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                store.observe_invite_relay_package_upload_work_without_active_space_grant(
                    now_unix_ms,
                )
            });
        let work = match observed {
            Ok(Some(work)) => work,
            Ok(None) => return None,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_UPLOAD_SNAPSHOT, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_PROGRESS_OBSERVE_WORK, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_UPLOAD_SNAPSHOT, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, true);
                self.host.record_sync_progress_store_cause(
                    crate::RuntimeDiagnosticStage::INVITE_UPLOAD_SNAPSHOT,
                    &error,
                );
                return Some(SpaceSyncStep::Handoff(
                    SyncProgressExecutorHandoff::GlobalRetry,
                ));
            }
        };
        if !work.is_due(now_unix_ms) {
            return Some(SpaceSyncStep::Settled);
        }
        let provided = match transport_provider
            .invite_transport(self.host.invite_upload_relay_call_timeout())
        {
            Ok(provided) => provided,
            Err(handoff) => return Some(SpaceSyncStep::Handoff(handoff)),
        };
        let worker = match self.invite_relay_package_upload_worker_for_sync_progress() {
            Ok(worker) => worker,
            Err(handoff) => return Some(SpaceSyncStep::Handoff(handoff)),
        };
        let cloud_session_fence = provided.cloud_session_fence;
        let upload = tokio::task::spawn_blocking(
            crate::runtime_authority::LocalBridgeDispatchAuthority::capture_current(move || {
                let mut transport = provided.transport;
                worker
                    .drain_one_invite_relay_package_upload_without_active_space_grant_for_sync_progress(
                        &mut transport,
                        now_unix_ms,
                    )
            }),
        )
        .await;
        let Ok(outcome) = upload else {
            self.host.record_sync_progress_fixed_cause(
                crate::RuntimeDiagnosticStage::INVITE_UPLOAD_WORKER_JOIN,
                crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_WORKER_JOIN_FAILED,
                true,
            );
            return Some(SpaceSyncStep::Progressed { follow_up: true });
        };
        if let Some(cause) = outcome.cause {
            self.diagnostics.record_runtime_operation_error(cause);
        }
        if outcome.cloud_session_expired {
            if let Some(fence) = cloud_session_fence.as_ref() {
                self.host
                    .clear_current_cloud_session_after_sync_progress_auth_rejection(true, fence);
            }
        }
        Some(match outcome.handoff {
            SyncProgressExecutorHandoff::ReclassifyDurableState => SpaceSyncStep::Progressed {
                follow_up: outcome.attempted,
            },
            handoff => SpaceSyncStep::Handoff(handoff),
        })
    }
}
