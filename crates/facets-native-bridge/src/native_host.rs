use crate::native_screens::{
    ForeignDeviceLinkScreen, ForeignRecoveryPhraseScreen, NativeDeviceLinkScreen,
    NativeVerificationWordsScreen, NativeWordComparison,
};
use crate::{workers, NativePlatform};
use facets_host::{CaptureApplySave, PickedFileKind, RuntimeRefresh};
use facets_runtime::FacetsRuntime;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct NativeHost(Arc<NativeHostState>);

struct NativeHostState {
    runtime: Arc<FacetsRuntime>,
    platform: Arc<dyn NativePlatform>,
    capture_parser: facets_ipc::CapturePreviewHost,
    unlock: facets_host::UnlockOrchestrator,
    screens: crate::NativeScreens,
    recovery_phrase_screen: ForeignRecoveryPhraseScreen,
    sync_link: facets_host::DesktopSyncLinkCoordinator,
    diagnostics: PathBuf,
}

impl NativeHost {
    pub(crate) fn new(
        runtime: FacetsRuntime,
        platform: Arc<dyn NativePlatform>,
        unlock: facets_host::UnlockOrchestrator,
        screens: crate::NativeScreens,
        directory: &Path,
        capture_parser: facets_ipc::CapturePreviewHost,
    ) -> Self {
        let diagnostics = directory.join("diagnostics");
        runtime.set_runtime_diagnostics_sink(Arc::new(
            facets_host::diagnostics::DiagnosticsSink::new(Some(diagnostics.clone())),
        ));
        let recovery_phrase_screen = ForeignRecoveryPhraseScreen::new(
            Arc::clone(&screens.recovery_phrase),
            runtime.runtime_diagnostics_recorder(),
        );
        Self(Arc::new(NativeHostState {
            runtime: Arc::new(runtime),
            platform,
            unlock,
            screens,
            recovery_phrase_screen,
            sync_link: facets_host::DesktopSyncLinkCoordinator::default(),
            diagnostics,
            capture_parser,
        }))
    }

    pub(crate) fn shared_runtime(&self) -> Arc<FacetsRuntime> {
        Arc::clone(&self.0.runtime)
    }

    #[cfg(test)]
    pub(crate) fn alive_probe(&self) -> impl Fn() -> bool {
        let state = Arc::downgrade(&self.0);
        move || state.strong_count() > 0
    }

    fn emit(&self, refresh: &RuntimeRefresh) {
        let platform = &self.0.platform;
        let _ = refresh.emit_updated(Some(&self.0.runtime), |event| {
            if let Some(json) = facets_host::document_editor_event(self, event) {
                platform.runtime_updated(json);
            }
            Ok::<(), std::convert::Infallible>(())
        });
    }

    async fn present_on_worker(&self, refresh: RuntimeRefresh) -> Result<(), &'static str> {
        let host = self.clone();
        workers()
            .spawn_blocking(move || facets_host::CommandHost::present(&host, refresh))
            .await
            .map_err(|error| {
                recorded_join_failure(
                    &self.0.runtime,
                    "native-runtime-refresh",
                    facets_runtime::TaskFailureSite::NativeRuntimeRefreshTask,
                    error,
                );
                "native-runtime-refresh-unavailable"
            })
    }

    async fn ask_platform<T: Send + 'static>(
        &self,
        question: impl FnOnce(&dyn NativePlatform) -> T + Send + 'static,
    ) -> Option<T> {
        let platform = Arc::clone(&self.0.platform);
        self.ask(move || question(platform.as_ref())).await
    }

    async fn ask<T: Send + 'static>(
        &self,
        question: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        match workers().spawn_blocking(question).await {
            Ok(answer) => Some(answer),
            Err(error) => {
                recorded_join_failure(
                    &self.0.runtime,
                    "native-platform",
                    facets_runtime::TaskFailureSite::NativePlatformTask,
                    error,
                );
                None
            }
        }
    }
}

pub(crate) fn recorded_join_failure(
    runtime: &FacetsRuntime,
    operation: &'static str,
    site: facets_runtime::TaskFailureSite,
    error: tokio::task::JoinError,
) -> facets_runtime::TaskFailure {
    let failure = if error.is_panic() {
        facets_runtime::TaskFailure::Panicked
    } else if error.is_cancelled() {
        facets_runtime::TaskFailure::Cancelled
    } else {
        facets_runtime::TaskFailure::JoinUnavailable
    };
    runtime
        .runtime_diagnostics_recorder()
        .record_runtime_local_failure(
            operation,
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            site.class(failure),
            false,
        );
    failure
}

impl facets_ipc::MembershipMutationHost for NativeHost {
    fn runtime(&self) -> &FacetsRuntime {
        &self.0.runtime
    }

    fn publish_local_change(&self) {
        let host = self.clone();
        workers().spawn_blocking(move || {
            facets_host::present_and_sync(
                &host,
                [
                    facets_ipc::AppRuntimeSurfaceDto::Spaces,
                    facets_ipc::AppRuntimeSurfaceDto::Home,
                ],
            );
        });
    }

    fn record_membership_readiness_transition(
        &self,
        stage: facets_runtime::RuntimeDiagnosticStage,
        status: &'static str,
        detail: Option<&'static str>,
    ) {
        self.0
            .runtime
            .runtime_diagnostics_recorder()
            .record_runtime_operation_transition(
                facets_ipc::membership_readiness_transition_diagnostic(stage, status, detail),
            );
    }
}

impl facets_host::CommandHost for NativeHost {
    fn present(&self, mut refresh: RuntimeRefresh) {
        refresh.merge(RuntimeRefresh::from_background(&self.0.runtime));
        self.emit(&refresh);
        let background = self.0.runtime.background();
        let actions = background.background_take_pending_actions();
        for action in &actions {
            let facets_runtime::BackgroundPlatformAction::ShowNotification(request) = action else {
                continue;
            };
            let handed_off = background.background_hand_off_notification(
                &request.notification_id,
                || facets_runtime::BackgroundNotificationAuthorization::Granted,
                |_| {
                    self.0.platform.show_notification(
                        request.notification_id.clone(),
                        facets_ipc::NoticeWords::from(&request.words),
                        request.route_path.as_deref() == Some("/spaces"),
                        facets_ipc::notice_alert(
                            &request.notification_id,
                            request.route_path.as_deref(),
                        ),
                    )
                },
            );
            if matches!(
                handed_off,
                facets_runtime::BackgroundNotificationHandoff::HandedOff(())
            ) {
                let _ = background.background_notification_delivered_for_presentation(
                    &request.notification_id,
                    facets_runtime::BackgroundNotificationPresentation::Full,
                );
            }
        }
        if actions.contains(&facets_runtime::BackgroundPlatformAction::WithdrawAllReminders) {
            self.0.platform.reminders_withdrawn();
        }
        if actions.contains(&facets_runtime::BackgroundPlatformAction::ReconcileReminders)
            || background.background_take_reminders_changed()
        {
            self.0.platform.reminders_changed();
        }
    }

    fn emit_refresh(&self, refresh: RuntimeRefresh) {
        self.emit(&refresh);
    }

    fn open_external_url(&self, url: &str) -> bool {
        self.0.platform.open_url(url.to_string(), None)
    }

    fn open_sign_in(&self, url: &str, return_address: &str) -> bool {
        self.0
            .platform
            .open_url(url.to_string(), Some(return_address.to_string()))
    }

    async fn pick_file(
        &self,
        _handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: PickedFileKind,
    ) -> Option<PathBuf> {
        self.ask_platform(move |platform| platform.pick_file(kind))
            .await
            .flatten()
            .map(PathBuf::from)
    }

    async fn choose_save_destination(
        &self,
        _handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: PickedFileKind,
        suggested_file_name: String,
    ) -> Option<PathBuf> {
        self.ask_platform(move |platform| {
            platform.choose_save_destination(kind, suggested_file_name)
        })
        .await
        .flatten()
        .map(PathBuf::from)
    }

    async fn print_document_pdf(
        &self,
        _handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        destination: PathBuf,
    ) -> bool {
        let Some(Some(pdf)) = self
            .ask_platform(|platform| platform.render_document_pdf())
            .await
        else {
            return false;
        };
        std::fs::write(destination, pdf).is_ok()
    }

    fn native_file_sources(
        &self,
        source: facets_ipc::EmbedNativeFilesSourceDto,
    ) -> Vec<facets_runtime::CreateProjectFileSource> {
        self.0
            .platform
            .native_file_paths(source)
            .into_iter()
            .map(|path| {
                facets_runtime::CreateProjectFileSource::NativePickedPath(PathBuf::from(path))
            })
            .collect()
    }

    fn reschedule_notifications(&self) {
        let _ = self
            .0
            .runtime
            .background()
            .background_take_reminders_changed();
        self.0.platform.reminders_changed();
    }

    fn record_runtime_operation_error(
        &self,
        event: facets_runtime::RuntimeOperationErrorDiagnostic,
    ) {
        facets_host::diagnostics::record_runtime_operation_error(Some(&self.0.diagnostics), event);
    }

    async fn compare_verification_words(
        &self,
        display: facets_runtime::ManualVerificationNativeDisplay,
        _cancel_epoch: u64,
    ) -> Result<facets_host::NativeManualVerificationOutcome, ()> {
        let request = NativeWordComparison {
            peer_display_name: display.peer_display_name,
            words: display.words,
            checksum_word: display.checksum_word,
            expires_at_unix_ms: display.expires_at_unix_ms,
        };
        let screen: Arc<dyn NativeVerificationWordsScreen> =
            Arc::clone(&self.0.screens.verification_words);
        let confirmed = self.ask(move || screen.compare(request)).await.ok_or(())?;
        let session_id = display.session_id;
        Ok(if confirmed {
            facets_host::NativeManualVerificationOutcome::Confirmed { session_id }
        } else {
            facets_host::NativeManualVerificationOutcome::Dismissed { session_id }
        })
    }

    async fn enter_recovery_phrase(
        &self,
        purpose: facets_host::RecoveryPhraseEntryPurpose,
    ) -> facets_host::RecoveryPhraseEntry {
        let screen = self.0.recovery_phrase_screen.clone();
        self.ask(move || screen.enter(purpose))
            .await
            .unwrap_or(Err("native-recovery-phrase-unavailable"))
    }

    fn recovery_phrase_screen(&self) -> impl facets_host::RecoveryPhraseScreen {
        self.0.recovery_phrase_screen.clone()
    }

    fn device_link_screen(&self) -> impl facets_host::DeviceLinkScreen + 'static {
        ForeignDeviceLinkScreen(
            Arc::clone(&self.0.screens.device_link) as Arc<dyn NativeDeviceLinkScreen>
        )
    }

    fn diagnostics_folder(&self) -> Option<PathBuf> {
        Some(self.0.diagnostics.clone())
    }

    fn manual_verification_cancel_epoch(&self) -> u64 {
        0
    }

    fn sync_link_coordinator(&self) -> &facets_host::DesktopSyncLinkCoordinator {
        &self.0.sync_link
    }

    fn restart(&self) {}

    fn sync_link_callback(&self) -> facets_runtime::RuntimeSyncLinkCallback {
        facets_runtime::RuntimeSyncLinkCallback::UniversalLink
    }

    fn spawn_background(&self, work: impl FnOnce() + Send + 'static) {
        workers().spawn_blocking(work);
    }

    fn spawn_async(&self, work: impl Future<Output = ()> + Send + 'static) {
        workers().spawn(work);
    }

    async fn run_blocking<T: Send + 'static>(
        &self,
        operation: &'static str,
        site: facets_runtime::TaskFailureSite,
        work: impl FnOnce(Self) -> T + Send + 'static,
    ) -> Result<T, facets_runtime::TaskFailure> {
        let host = self.clone();
        workers()
            .spawn_blocking(move || work(host))
            .await
            .map_err(|error| recorded_join_failure(&self.0.runtime, operation, site, error))
    }

    fn capture_parser(&self) -> &facets_ipc::CapturePreviewHost {
        &self.0.capture_parser
    }

    fn unlock_orchestrator(&self) -> &facets_host::UnlockOrchestrator {
        &self.0.unlock
    }

    async fn present_and_sync_async(&self, refresh: RuntimeRefresh) {
        let _recorded = self.present_on_worker(refresh).await;
        self.0.runtime.sync_service_host().request_sync();
    }

    fn capture_apply_save<T>(
        &self,
        _capability: &str,
        _client_mutation_id: &str,
        _apply: impl FnOnce(&str) -> T,
        _applied: impl FnOnce(&T) -> bool,
    ) -> CaptureApplySave<T> {
        CaptureApplySave::Denied
    }
}

#[derive(Clone)]
pub(crate) struct NativeSyncHooks(pub(crate) NativeHost);

impl facets_runtime::SyncServiceHostHooks for NativeSyncHooks {
    fn runtime(&self) -> &FacetsRuntime {
        &self.0 .0.runtime
    }

    fn spawn_sync_service_run(&self, run: impl Future<Output = ()> + Send + 'static) {
        workers().spawn(run);
    }

    fn spawn_sync_service(&self, service: impl Future<Output = ()> + Send + 'static) {
        workers().spawn(service);
    }

    async fn run_blocking<F, T>(
        &self,
        job: F,
    ) -> Result<T, facets_runtime::RuntimeDiagnosticErrorClass>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let site = facets_runtime::TaskFailureSite::NativeSyncServiceTask;
        workers().spawn_blocking(job).await.map_err(|error| {
            site.class(recorded_join_failure(
                self.runtime(),
                "native-sync-service",
                site,
                error,
            ))
        })
    }

    fn log_sync_service_failure(&self, cause: facets_runtime::RuntimeDiagnosticErrorClass) {
        self.runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                "sync-service-host",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                cause,
                false,
            );
    }

    async fn wait_until_unix_ms(&self, deadline_unix_ms: u64) {
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().unwrap_or(deadline_unix_ms);
        facets_clock_entropy::sleep(std::time::Duration::from_millis(
            deadline_unix_ms.saturating_sub(now_unix_ms),
        ))
        .await;
    }

    async fn present_sync_round(
        &self,
        changes: facets_runtime::SyncRoundChanges,
    ) -> Result<(), &'static str> {
        self.0
            .present_on_worker(RuntimeRefresh::from_sync_round(&changes))
            .await
    }
}
