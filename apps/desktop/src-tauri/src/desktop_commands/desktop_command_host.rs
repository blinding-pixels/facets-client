use super::capture_apply::CaptureApplyBridge;
use super::desktop_command_error::DesktopCommandError;
use crate::shell::DesktopRuntimeRefreshHost;
use std::path::PathBuf;
use tauri::{Manager, Wry};

#[derive(Clone)]
pub(crate) struct DesktopCommandHost {
    app: tauri::AppHandle<Wry>,
    window_label: Option<String>,
}

impl DesktopCommandHost {
    pub(crate) fn new(app: &tauri::AppHandle<Wry>) -> Self {
        Self {
            app: app.clone(),
            window_label: None,
        }
    }

    pub(crate) async fn on_host_refresh_thread<T: Send + 'static>(
        self,
        work: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> T {
        let diagnostics = self
            .app
            .state::<facets_runtime::FacetsRuntime>()
            .runtime_diagnostics_recorder();
        crate::shell::run_host_refresh_on_blocking_thread(diagnostics, move || work(&self))
            .await
            .unwrap_or_else(|_recorded| std::process::abort())
    }

    pub(crate) fn app(&self) -> &tauri::AppHandle<Wry> {
        &self.app
    }

    pub(crate) fn for_window(app: &tauri::AppHandle<Wry>, window: &tauri::WebviewWindow) -> Self {
        Self {
            app: app.clone(),
            window_label: Some(window.label().to_string()),
        }
    }
}

impl facets_ipc::MembershipMutationHost for DesktopCommandHost {
    fn runtime(&self) -> &facets_runtime::FacetsRuntime {
        self.app.state::<facets_runtime::FacetsRuntime>().inner()
    }

    fn publish_local_change(&self) {
        let app = self.app.clone();
        facets_sync::launch(async move {
            if let Err(reason) = crate::hosts::sync_runtime_to_host_with_refresh_async(
                &app,
                facets_host::RuntimeRefresh::from_surfaces([
                    facets_ipc::AppRuntimeSurfaceDto::Spaces,
                    facets_ipc::AppRuntimeSurfaceDto::Home,
                ]),
            )
            .await
            {
                app.state::<facets_runtime::FacetsRuntime>().runtime_diagnostics_recorder().record_runtime_local_failure(facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_CHANGE_REFRESH.as_str(), facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, match reason { "desktop-runtime-refresh-unavailable" => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_CHANGE_REFRESH, _ => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_CHANGE_REFRESH_UNEXPECTED_REASON }, false);
            }
        });
    }

    fn record_membership_readiness_transition(
        &self,
        stage: facets_runtime::RuntimeDiagnosticStage,
        status: &'static str,
        detail: Option<&'static str>,
    ) {
        crate::diagnostics::record_runtime_operation_transition(
            &self.app,
            facets_ipc::membership_readiness_transition_diagnostic(stage, status, detail),
        );
    }
}

impl facets_host::CommandHost for DesktopCommandHost {
    fn present(&self, refresh: facets_host::RuntimeRefresh) {
        let runtime = self.app.state::<facets_runtime::FacetsRuntime>();
        crate::hosts::sync_runtime_to_host_without_sync_request_with_refresh(
            &self.app, &runtime, refresh,
        );
    }

    fn emit_refresh(&self, refresh: facets_host::RuntimeRefresh) {
        let refresh_host = self.app.state::<DesktopRuntimeRefreshHost>();
        let mut cycle = refresh_host.begin_cycle();
        cycle.record_refresh(refresh);
        cycle.drain(&self.app);
    }

    fn open_external_url(&self, url: &str) -> bool {
        crate::native::open_external_url(url).is_ok()
    }

    async fn pick_file(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: facets_host::PickedFileKind,
    ) -> Option<PathBuf> {
        if !handoff.still_live() {
            return None;
        }
        let dialog = rfd::AsyncFileDialog::new();
        let dialog = match dialog_filter(kind) {
            Some((name, extensions)) => dialog.add_filter(name, extensions),
            None => dialog,
        };
        dialog
            .pick_file()
            .await
            .map(|picked| picked.path().to_path_buf())
    }

    async fn choose_save_destination(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: facets_host::PickedFileKind,
        suggested_file_name: String,
    ) -> Option<PathBuf> {
        if !handoff.still_live() {
            return None;
        }
        let dialog = rfd::AsyncFileDialog::new();
        let dialog = match dialog_filter(kind) {
            Some((name, extensions)) => dialog.add_filter(name, extensions),
            None => dialog,
        };
        dialog
            .set_file_name(suggested_file_name)
            .save_file()
            .await
            .map(|chosen| chosen.path().to_path_buf())
    }

    async fn print_document_pdf(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        destination: PathBuf,
    ) -> bool {
        let window = self
            .window_label
            .as_deref()
            .and_then(|label| self.app.get_webview_window(label));
        match window {
            Some(window) if handoff.still_live() => {
                crate::native::print_webview_to_pdf(&self.app, window, destination).await
            }
            Some(_) | None => false,
        }
    }

    fn native_file_sources(
        &self,
        source: facets_ipc::EmbedNativeFilesSourceDto,
    ) -> Vec<facets_runtime::CreateProjectFileSource> {
        match source {
            facets_ipc::EmbedNativeFilesSourceDto::Drop { drop_id } => self
                .app
                .state::<crate::shell::DroppedFiles>()
                .take_dropped_paths(&drop_id)
                .into_iter()
                .map(facets_runtime::CreateProjectFileSource::NativePickedPath)
                .collect(),
            facets_ipc::EmbedNativeFilesSourceDto::Clipboard => clipboard_files(),
        }
    }

    fn record_runtime_operation_error(
        &self,
        event: facets_runtime::RuntimeOperationErrorDiagnostic,
    ) {
        crate::diagnostics::record_runtime_operation_error(&self.app, event);
    }

    async fn compare_verification_words(
        &self,
        native_display: facets_runtime::ManualVerificationNativeDisplay,
        cancel_epoch: u64,
    ) -> Result<facets_host::NativeManualVerificationOutcome, ()> {
        let runtime = self.app.state::<facets_runtime::FacetsRuntime>();
        let diagnostics = runtime.runtime_diagnostics_recorder();
        facets_sync::run_blocking(crate::diagnostics::store_worker(move || {
            crate::native::run_native_manual_verification_flow(
                native_display,
                cancel_epoch,
                diagnostics,
            )
        }))
        .await
        .map_err(|error| {
            DesktopCommandError::record_join_failure(
                &runtime,
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MANUAL_VERIFICATION_WORKER,
                &error,
            );
        })
    }

    fn reschedule_notifications(&self) {
        self.app
            .state::<crate::hosts::BackgroundNotificationHost>()
            .sync_runtime_actions(&self.app);
        let _ = crate::shell::emit_background_status(
            &self.app,
            &self.app.state::<facets_runtime::FacetsRuntime>(),
        );
    }

    fn ask_notification_permission(&self) {
        if let Some(host) = self
            .app
            .try_state::<crate::hosts::BackgroundNotificationHost>()
        {
            host.ask_permission(&self.app);
        }
    }

    async fn enter_recovery_phrase(
        &self,
        purpose: facets_host::RecoveryPhraseEntryPurpose,
    ) -> facets_host::RecoveryPhraseEntry {
        crate::native::enter_native_recovery_phrase(&self.app, purpose).await
    }

    fn recovery_phrase_screen(&self) -> impl facets_host::RecoveryPhraseScreen {
        crate::native::NativeRecoveryPhraseWindow::new(&self.app)
    }

    fn device_link_screen(&self) -> impl facets_host::DeviceLinkScreen + 'static {
        crate::platform_unlock::DesktopDeviceLinkWindow::new(
            &self.app.state::<facets_runtime::FacetsRuntime>(),
        )
    }

    fn manual_verification_cancel_epoch(&self) -> u64 {
        crate::native::native_manual_verification_cancel_epoch()
    }

    fn sync_link_coordinator(&self) -> &facets_host::DesktopSyncLinkCoordinator {
        self.app
            .state::<facets_host::DesktopSyncLinkCoordinator>()
            .inner()
    }

    fn diagnostics_folder(&self) -> Option<PathBuf> {
        crate::diagnostics::folder(&self.app)
    }

    fn restart(&self) {
        self.app.restart()
    }

    fn sync_link_callback(&self) -> facets_runtime::RuntimeSyncLinkCallback {
        facets_runtime::RuntimeSyncLinkCallback::DesktopScheme
    }

    fn spawn_background(&self, work: impl FnOnce() + Send + 'static) {
        facets_sync::run_blocking(work);
    }

    fn spawn_async(&self, work: impl std::future::Future<Output = ()> + Send + 'static) {
        facets_sync::launch(work);
    }

    async fn run_blocking<T: Send + 'static>(
        &self,
        operation: &'static str,
        site: facets_runtime::TaskFailureSite,
        work: impl FnOnce(Self) -> T + Send + 'static,
    ) -> Result<T, facets_runtime::TaskFailure> {
        let host = self.clone();
        facets_sync::run_blocking(crate::diagnostics::store_worker(move || work(host)))
            .await
            .map_err(|error| {
                let failure = DesktopCommandError::from_join_error(&error);
                self.app
                    .state::<facets_runtime::FacetsRuntime>()
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        operation,
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        failure.class(site),
                        false,
                    );
                failure.0
            })
    }

    fn capture_parser(&self) -> &facets_ipc::CapturePreviewHost {
        self.app.state::<facets_ipc::CapturePreviewHost>().inner()
    }

    fn unlock_orchestrator(&self) -> &facets_host::UnlockOrchestrator {
        &self
            .app
            .state::<crate::platform_unlock::DesktopUnlockOrchestrator>()
            .inner()
            .core
    }

    async fn present_and_sync_async(&self, refresh: facets_host::RuntimeRefresh) {
        super::helpers::sync_runtime_to_host_recording_refresh_failure(
            &self.app,
            refresh,
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MUTATION_ALL_SURFACES_REFRESH,
            facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MUTATION_ALL_SURFACES_REFRESH_UNEXPECTED_REASON,
        )
        .await;
    }

    fn before_presentation_lock(&self) {
        crate::hosts::before_presentation_lock(&self.app);
    }

    fn after_presentation_lock(&self) {
        crate::hosts::after_presentation_lock(&self.app);
    }

    fn capture_apply_save<T>(
        &self,
        capability: &str,
        client_mutation_id: &str,
        apply: impl FnOnce(&str) -> T,
        applied: impl FnOnce(&T) -> bool,
    ) -> facets_host::CaptureApplySave<T> {
        let Some(window_label) = self.window_label.as_deref() else {
            return facets_host::CaptureApplySave::Denied;
        };
        let bridge = self.app.state::<CaptureApplyBridge>();
        match bridge.begin_durable_save(window_label, capability, client_mutation_id) {
            Ok(Some((authority_fingerprint, Some(authority)))) => {
                let response = authority.with_current_authority(|| apply(&authority_fingerprint));
                bridge.record_durable_save_result(window_label, capability, applied(&response));
                facets_host::CaptureApplySave::Applied(response)
            }
            Ok(Some((_, None))) => {
                bridge.record_durable_save_result(window_label, capability, false);
                facets_host::CaptureApplySave::Denied
            }
            Ok(None) => facets_host::CaptureApplySave::Denied,
            Err(cause) => {
                self.app
                    .state::<facets_runtime::FacetsRuntime>()
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "capture-apply-durable-save",
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        cause,
                        false,
                    );
                facets_host::CaptureApplySave::Unavailable
            }
        }
    }
}

fn dialog_filter(
    kind: facets_host::PickedFileKind,
) -> Option<(&'static str, &'static [&'static str])> {
    match kind {
        facets_host::PickedFileKind::Any | facets_host::PickedFileKind::Backup => None,
        facets_host::PickedFileKind::Markdown => Some(("Markdown", &["md", "markdown"])),
        facets_host::PickedFileKind::Pdf => Some(("PDF", &["pdf"])),
        facets_host::PickedFileKind::Word => Some(("Word document", &["docx"])),
        facets_host::PickedFileKind::Image => Some(("Images", &["jpg", "jpeg", "png", "webp"])),
    }
}

fn clipboard_files() -> Vec<facets_runtime::CreateProjectFileSource> {
    use image::ImageEncoder;
    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return Vec::new();
    };
    if let Ok(paths) = clipboard.get().file_list() {
        return paths
            .into_iter()
            .map(facets_runtime::CreateProjectFileSource::NativePickedPath)
            .collect();
    }
    let Ok(image) = clipboard.get_image() else {
        return Vec::new();
    };
    let mut png = Vec::new();
    let encoded = image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(
        &image.bytes,
        image.width as u32,
        image.height as u32,
        image::ExtendedColorType::Rgba8,
    );
    drop(image);
    if encoded.is_err() {
        return Vec::new();
    }
    vec![facets_runtime::CreateProjectFileSource::PlaintextBytes {
        display_name: "Pasted image.png".to_string(),
        plaintext_bytes: png,
    }]
}
