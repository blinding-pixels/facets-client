use facets_ipc::AppRuntimeSurfaceDto;
use facets_runtime::FacetsRuntime;
use std::future::Future;
use std::path::PathBuf;

pub trait CommandHost: facets_ipc::MembershipMutationHost + Clone {
    fn present(&self, refresh: RuntimeRefresh);

    fn emit_refresh(&self, refresh: RuntimeRefresh);

    fn open_external_url(&self, url: &str) -> bool;

    fn open_sign_in(&self, url: &str, _return_address: &str) -> bool {
        self.open_external_url(url)
    }

    fn pick_file(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: PickedFileKind,
    ) -> impl Future<Output = Option<PathBuf>> + Send;

    fn choose_save_destination(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        kind: PickedFileKind,
        suggested_file_name: String,
    ) -> impl Future<Output = Option<PathBuf>> + Send;

    fn print_document_pdf(
        &self,
        handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        destination: PathBuf,
    ) -> impl Future<Output = bool> + Send;

    fn native_file_sources(
        &self,
        source: facets_ipc::EmbedNativeFilesSourceDto,
    ) -> Vec<facets_runtime::CreateProjectFileSource>;

    fn reschedule_notifications(&self);

    fn ask_notification_permission(&self) {}

    fn record_runtime_operation_error(
        &self,
        event: facets_runtime::RuntimeOperationErrorDiagnostic,
    );

    fn compare_verification_words(
        &self,
        display: facets_runtime::ManualVerificationNativeDisplay,
        cancel_epoch: u64,
    ) -> impl Future<Output = Result<crate::NativeManualVerificationOutcome, ()>> + Send;

    fn enter_recovery_phrase(
        &self,
        purpose: crate::RecoveryPhraseEntryPurpose,
    ) -> impl Future<Output = crate::RecoveryPhraseEntry> + Send;

    fn recovery_phrase_screen(&self) -> impl crate::RecoveryPhraseScreen;

    fn device_link_screen(&self) -> impl crate::DeviceLinkScreen + 'static;

    fn diagnostics_folder(&self) -> Option<PathBuf>;

    fn manual_verification_cancel_epoch(&self) -> u64;

    fn sync_link_coordinator(&self) -> &crate::DesktopSyncLinkCoordinator;

    fn restart(&self);

    fn sync_link_callback(&self) -> facets_runtime::RuntimeSyncLinkCallback;

    fn spawn_background(&self, work: impl FnOnce() + Send + 'static);

    fn spawn_async(&self, work: impl Future<Output = ()> + Send + 'static);

    fn run_blocking<T: Send + 'static>(
        &self,
        operation: &'static str,
        site: facets_runtime::TaskFailureSite,
        work: impl FnOnce(Self) -> T + Send + 'static,
    ) -> impl Future<Output = Result<T, facets_runtime::TaskFailure>> + Send;

    fn capture_parser(&self) -> &facets_ipc::CapturePreviewHost;

    fn unlock_orchestrator(&self) -> &crate::UnlockOrchestrator;

    fn present_and_sync_async(&self, refresh: RuntimeRefresh) -> impl Future<Output = ()> + Send;

    fn before_presentation_lock(&self) {}

    fn after_presentation_lock(&self) {}

    fn capture_apply_save<T>(
        &self,
        capability: &str,
        client_mutation_id: &str,
        apply: impl FnOnce(&str) -> T,
        applied: impl FnOnce(&T) -> bool,
    ) -> CaptureApplySave<T>;
}

pub enum CaptureApplySave<T> {
    Applied(T),
    Denied,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum PickedFileKind {
    Any,
    Markdown,
    Pdf,
    Word,
    Image,
    Backup,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeRefresh {
    invalidated: Vec<AppRuntimeSurfaceDto>,
    retracted_space_ids: Vec<facets_sync::SpaceId>,
}

impl RuntimeRefresh {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn from_surfaces(surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>) -> Self {
        let mut refresh = Self::none();
        refresh.extend(surfaces);
        refresh
    }

    pub fn invalidated(&self) -> &[AppRuntimeSurfaceDto] {
        &self.invalidated
    }

    pub fn invalidate(&mut self, surface: AppRuntimeSurfaceDto) {
        if !self.invalidated.contains(&surface) {
            self.invalidated.push(surface);
        }
    }

    pub fn extend(&mut self, surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>) {
        for surface in surfaces {
            self.invalidate(surface);
        }
    }

    pub fn retract_spaces(&mut self, space_ids: impl IntoIterator<Item = facets_sync::SpaceId>) {
        for space_id in space_ids {
            if !self.retracted_space_ids.contains(&space_id) {
                self.retracted_space_ids.push(space_id);
            }
        }
    }

    pub fn merge(&mut self, refresh: Self) {
        self.extend(refresh.invalidated);
        self.retract_spaces(refresh.retracted_space_ids);
    }

    pub fn from_sync_round(changes: &facets_runtime::SyncRoundChanges) -> Self {
        use facets_runtime::SyncRoundChangedArea as Area;
        let mut refresh =
            Self::from_surfaces(changes.changed_areas().iter().map(|area| match area {
                Area::Spaces => AppRuntimeSurfaceDto::Spaces,
                Area::Home => AppRuntimeSurfaceDto::Home,
                Area::Workspace => AppRuntimeSurfaceDto::Workspace,
                Area::AccountSettings => AppRuntimeSurfaceDto::AccountSettings,
                Area::Profile => AppRuntimeSurfaceDto::Profile,
            }));
        refresh.retract_spaces(changes.retracted_space_ids().iter().cloned());
        refresh
    }

    pub fn from_background(runtime: &FacetsRuntime) -> Self {
        let mut refresh = Self::none();
        if runtime.background().background_take_home_read_model_dirty() {
            refresh.invalidate(AppRuntimeSurfaceDto::Home);
        }
        refresh
    }

    pub fn emit_updated<E>(
        &self,
        runtime: Option<&FacetsRuntime>,
        emit: impl FnOnce(facets_ipc::AppRuntimeUpdatedEventDto) -> Result<(), E>,
    ) -> Result<(), E> {
        if self.invalidated.is_empty() && self.retracted_space_ids.is_empty() {
            return Ok(());
        }
        if runtime.is_some_and(|runtime| runtime.authority().presentation_locked()) {
            return Ok(());
        }
        let read_generation = facets_ipc::current_app_runtime_generation();
        let surfaces = runtime.and_then(|runtime| {
            facets_ipc::query_app_runtime_surface_patch(runtime, &self.invalidated)
        });
        let event = || {
            emit(facets_ipc::app_runtime_updated_event(
                self.invalidated.clone(),
                surfaces,
                read_generation,
                self.retracted_space_ids.clone(),
            ))
        };
        match runtime {
            Some(runtime) => runtime
                .authority()
                .present_unless_locked(event)
                .unwrap_or(Ok(())),
            None => event(),
        }
    }
}

pub fn present(host: &impl CommandHost, surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>) {
    host.present(RuntimeRefresh::from_surfaces(surfaces));
}

pub fn present_and_sync(
    host: &impl CommandHost,
    surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>,
) {
    present(host, surfaces);
    host.runtime().sync_service_host().request_sync();
}

pub fn refresh_only(
    host: &impl CommandHost,
    surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>,
) {
    host.emit_refresh(RuntimeRefresh::from_surfaces(surfaces));
}

pub fn present_local_change(
    host: &impl CommandHost,
    surfaces: impl IntoIterator<Item = AppRuntimeSurfaceDto>,
    wake: facets_dispatch::LocalChangeSyncWake,
) {
    match wake {
        facets_dispatch::LocalChangeSyncWake::RefreshOnly => refresh_only(host, surfaces),
        facets_dispatch::LocalChangeSyncWake::Lane {
            scope_id,
            stream_id,
        } => {
            present(host, surfaces);
            host.runtime()
                .sync_service_host()
                .request_sync_scope(&scope_id, &stream_id);
        }
        facets_dispatch::LocalChangeSyncWake::AllScopes => present_and_sync(host, surfaces),
    }
}

pub fn present_local_bridge_change(
    host: &impl CommandHost,
    command: &str,
    response: &serde_json::Value,
) {
    let surfaces = match command {
        facets_dispatch::FACETS_ACCOUNT_SET_SETTING => vec![AppRuntimeSurfaceDto::AccountSettings],
        facets_dispatch::FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT
        | facets_dispatch::FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT => {
            vec![AppRuntimeSurfaceDto::Spaces]
        }
        facets_dispatch::FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE => {
            vec![AppRuntimeSurfaceDto::Documents]
        }
        _ => vec![
            AppRuntimeSurfaceDto::Spaces,
            AppRuntimeSurfaceDto::Home,
            AppRuntimeSurfaceDto::Workspace,
        ],
    };
    present_local_change(
        host,
        surfaces,
        facets_dispatch::local_bridge_change_sync_wake(host.runtime(), command, response),
    );
}

pub fn open_host_services(host: &impl CommandHost) {
    crate::observe_file_upload_state_changes(host);
    let runtime = host.runtime();
    let diagnostics = runtime.runtime_diagnostics_recorder();
    let outbox = facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_OUTBOX_RESTART_RECONCILIATION;
    if let Err(error) = runtime.reconcile_sync_outbox_restart_state() {
        diagnostics.record_runtime_local_failure(
            outbox.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            outbox,
            false,
        );
        diagnostics.record_runtime_local_failure(
            outbox.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            facets_runtime::runtime_store_error_diagnostic_class(&error),
            false,
        );
    }
    let background =
        facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_BACKGROUND_RESTART_RECONCILIATION;
    if let Err(error) = runtime.background().reconcile_background_restart_state() {
        diagnostics.record_runtime_local_failure(
            background.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            background,
            false,
        );
        diagnostics.record_runtime_local_failure(
            background.as_str(),
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            error.diagnostic_class(),
            false,
        );
    }
}

pub const ALL_RUNTIME_SURFACES: [AppRuntimeSurfaceDto; 5] = [
    AppRuntimeSurfaceDto::Runtime,
    AppRuntimeSurfaceDto::Workspace,
    AppRuntimeSurfaceDto::Profile,
    AppRuntimeSurfaceDto::Spaces,
    AppRuntimeSurfaceDto::Home,
];

pub const COMMANDS_ALLOWED_WHILE_LOCKED: &[&str] = &[
    "alert_response",
    "app_leaving",
    "background_sync",
    "device_settings",
    "facets_account_query_status",
    "facets_account_receive_sync_link_callback",
    "facets_backend_status",
    "facets_background_status",
    "facets_diagnostics_record_web_event",
    "facets_diagnostics_status",
    "facets_diagnostics_prepare_problem_report",
    "facets_feedback_send",
    "facets_documents_save_document_update",
    "facets_relay_status",
    "facets_reminders_query_upcoming",
    "facets_shell_open_legal_page",
    "facets_space_operational_surface_apply_mutation",
    "facets_sync_status",
    "facets_vault_lock",
    "facets_vault_unlock",
    "facets_window_pending_saves_flushed",
    "facets_window_set_menu_shortcuts",
    "register_for_pushes",
    "reminder_alert_action",
];

pub const LOCKED_COMMAND_REFUSAL: &str = "facets-locked";

pub fn refused_while_locked(command: &str, runtime: Option<&FacetsRuntime>) -> bool {
    !COMMANDS_ALLOWED_WHILE_LOCKED.contains(&command)
        && runtime.is_none_or(|runtime| runtime.authority().presentation_locked())
}
