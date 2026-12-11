#![deny(unreachable_pub)]
uniffi::setup_scaffolding!();

mod generated;
mod native_host;
mod native_screens;
#[cfg(feature = "test-support")]
mod scenario_host;

use native_host::{NativeHost, NativeSyncHooks};
pub use native_screens::{
    NativeDeviceLinkAnswer, NativeDeviceLinkScreen, NativeRecoveryPhraseScreen,
    NativeVerificationWordsScreen, NativeWordComparison,
};
#[cfg(feature = "test-support")]
pub use scenario_host::{ScenarioHostOpening, ScenarioRefusal, ScenarioRuntime};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

static WORKERS: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .thread_name("facets-native-host")
        .enable_all()
        .build()
        .expect("the native host needs its worker threads")
});

#[uniffi::export(with_foreign)]
pub trait NativePlatform: Send + Sync {
    fn runtime_updated(&self, editor_event_json: String);

    fn open_url(&self, url: String, return_address: Option<String>) -> bool;

    fn open_file(&self, path: String) -> bool;

    fn pick_file(&self, kind: facets_host::PickedFileKind) -> Option<String>;

    fn choose_save_destination(
        &self,
        kind: facets_host::PickedFileKind,
        suggested_file_name: String,
    ) -> Option<String>;

    fn render_document_pdf(&self) -> Option<Vec<u8>>;

    fn native_file_paths(&self, source: facets_ipc::EmbedNativeFilesSourceDto) -> Vec<String>;

    fn reminders_changed(&self);

    fn reminders_withdrawn(&self);

    fn show_notification(
        &self,
        notification_id: String,
        words: facets_ipc::NoticeWords,
        opens_pending_invites: bool,
        alert: Option<facets_ipc::NoticeAlert>,
    );
}

#[uniffi::export(with_foreign)]
pub trait NativePlatformUnlockKey: Send + Sync {
    fn perform(
        &self,
        operation: facets_host::PlatformUnlockOperation,
        request_json: String,
        cancel_epoch: u64,
    ) -> u64;

    fn release(&self, response: u64);

    fn cancel_before(&self, cancel_epoch: u64);
}

struct ForeignPlatformUnlockKey(Arc<dyn NativePlatformUnlockKey>);

impl facets_host::PlatformUnlockKey for ForeignPlatformUnlockKey {
    fn perform(
        &self,
        operation: facets_host::PlatformUnlockOperation,
        request_json: &str,
        cancel_epoch: u64,
    ) -> Result<facets_runtime::Zeroizing<Vec<u8>>, facets_host::PlatformUnlockTransportFailure>
    {
        let response = self
            .0
            .perform(operation, request_json.to_string(), cancel_epoch);
        let raw = usize::try_from(response)
            .map(std::ptr::with_exposed_provenance_mut::<std::ffi::c_char>)
            .or(Err(facets_host::PlatformUnlockTransportFailure::NoResponse))?;
        unsafe {
            facets_host::take_platform_unlock_response(raw, |raw| {
                self.0.release(raw.expose_provenance() as u64)
            })
        }
        .ok_or(facets_host::PlatformUnlockTransportFailure::NoResponse)
    }

    fn cancel_before(&self, cancel_epoch: u64) {
        self.0.cancel_before(cancel_epoch);
    }
}

#[cfg(test)]
#[path = "platform_unlock_key_tests.rs"]
mod platform_unlock_key_tests;

#[cfg(test)]
#[path = "host_reopen_tests.rs"]
mod host_reopen_tests;

#[derive(Debug, uniffi::Error)]
pub enum NativeBridgeError {
    Locked,
    Closed,
    Refused {
        reason: facets_ipc::SpaceRefusalReasonDto,
    },
    Failed {
        failure: facets_bridge::PublicFailure,
    },
    ProblemReportRefused {
        reason: facets_ipc::ProblemReportExportErrorDto,
    },
    WorkerUnavailable,
}

impl std::fmt::Display for NativeBridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Locked => "facets-locked",
            Self::Closed => "facets-host-closed",
            Self::Refused { .. } => "facets-refused",
            Self::Failed { .. } => "facets-failed",
            Self::ProblemReportRefused { .. } => "facets-problem-report-refused",
            Self::WorkerUnavailable => "facets-worker-unavailable",
        })
    }
}

impl std::error::Error for NativeBridgeError {}

impl From<facets_ipc::OpaqueStoreErrorDto> for NativeBridgeError {
    fn from(error: facets_ipc::OpaqueStoreErrorDto) -> Self {
        Self::Refused {
            reason: error.reason,
        }
    }
}

impl From<facets_bridge::PublicFailure> for NativeBridgeError {
    fn from(failure: facets_bridge::PublicFailure) -> Self {
        Self::Failed { failure }
    }
}

impl From<facets_ipc::ProblemReportExportErrorDto> for NativeBridgeError {
    fn from(reason: facets_ipc::ProblemReportExportErrorDto) -> Self {
        Self::ProblemReportRefused { reason }
    }
}

impl From<facets_runtime::TaskFailure> for NativeBridgeError {
    fn from(_recorded: facets_runtime::TaskFailure) -> Self {
        Self::WorkerUnavailable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DeviceLockAfterDto {
    Immediately,
    OneMinute,
    FiveMinutes,
    FifteenMinutes,
    OneHour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DeviceNotificationShowDto {
    Content,
    NameOnly,
    Nothing,
}

#[derive(uniffi::Record)]
pub struct DeviceSettingsDto {
    pub lock_after: DeviceLockAfterDto,
    pub lock_after_seconds: u32,
    pub notification_show: DeviceNotificationShowDto,
}

impl From<facets_runtime::DeviceSettings> for DeviceSettingsDto {
    fn from(settings: facets_runtime::DeviceSettings) -> Self {
        use facets_runtime::{DeviceLockAfter as Lock, DeviceNotificationShow as Show};
        Self {
            lock_after: match settings.lock_after {
                Lock::Immediately => DeviceLockAfterDto::Immediately,
                Lock::OneMinute => DeviceLockAfterDto::OneMinute,
                Lock::FiveMinutes => DeviceLockAfterDto::FiveMinutes,
                Lock::FifteenMinutes => DeviceLockAfterDto::FifteenMinutes,
                Lock::OneHour => DeviceLockAfterDto::OneHour,
            },
            lock_after_seconds: settings.lock_after.seconds(),
            notification_show: match settings.notification_show {
                Show::Content => DeviceNotificationShowDto::Content,
                Show::NameOnly => DeviceNotificationShowDto::NameOnly,
                Show::Nothing => DeviceNotificationShowDto::Nothing,
            },
        }
    }
}

fn device_settings(
    lock_after: DeviceLockAfterDto,
    notification_show: DeviceNotificationShowDto,
) -> facets_runtime::DeviceSettings {
    use facets_runtime::{DeviceLockAfter as Lock, DeviceNotificationShow as Show};
    facets_runtime::DeviceSettings {
        lock_after: match lock_after {
            DeviceLockAfterDto::Immediately => Lock::Immediately,
            DeviceLockAfterDto::OneMinute => Lock::OneMinute,
            DeviceLockAfterDto::FiveMinutes => Lock::FiveMinutes,
            DeviceLockAfterDto::FifteenMinutes => Lock::FifteenMinutes,
            DeviceLockAfterDto::OneHour => Lock::OneHour,
        },
        notification_show: match notification_show {
            DeviceNotificationShowDto::Content => Show::Content,
            DeviceNotificationShowDto::NameOnly => Show::NameOnly,
            DeviceNotificationShowDto::Nothing => Show::Nothing,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AddDraftKindDto {
    Task,
    Event,
    Reminder,
    Thought,
}

#[derive(uniffi::Record)]
pub struct AddDraftDto {
    pub kind: AddDraftKindDto,
    pub sentence: String,
}

impl From<facets_runtime::AddDraft> for AddDraftDto {
    fn from(draft: facets_runtime::AddDraft) -> Self {
        use facets_runtime::AddDraftKind as Kind;
        let kind = match draft.kind {
            Kind::Task => AddDraftKindDto::Task,
            Kind::Event => AddDraftKindDto::Event,
            Kind::Reminder => AddDraftKindDto::Reminder,
            Kind::Thought => AddDraftKindDto::Thought,
        };
        Self {
            kind,
            sentence: draft.sentence,
        }
    }
}

impl From<AddDraftDto> for facets_runtime::AddDraft {
    fn from(draft: AddDraftDto) -> Self {
        use facets_runtime::AddDraftKind as Kind;
        let kind = match draft.kind {
            AddDraftKindDto::Task => Kind::Task,
            AddDraftKindDto::Event => Kind::Event,
            AddDraftKindDto::Reminder => Kind::Reminder,
            AddDraftKindDto::Thought => Kind::Thought,
        };
        Self {
            kind,
            sentence: draft.sentence,
        }
    }
}

#[derive(uniffi::Record)]
pub struct FileEmbedData {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

pub(crate) struct NativeScreens {
    pub(crate) recovery_phrase: Arc<dyn NativeRecoveryPhraseScreen>,
    pub(crate) device_link: Arc<dyn NativeDeviceLinkScreen>,
    pub(crate) verification_words: Arc<dyn NativeVerificationWordsScreen>,
}

#[derive(uniffi::Object)]
pub struct FacetsHost {
    host: NativeHost,
    closed: AtomicBool,
}

#[uniffi::export]
impl FacetsHost {
    #[uniffi::constructor]
    pub fn open(
        application_support_directory: String,
        capture_parser_directory: String,
        platform: Arc<dyn NativePlatform>,
        platform_unlock_key: Arc<dyn NativePlatformUnlockKey>,
        recovery_phrase_screen: Arc<dyn NativeRecoveryPhraseScreen>,
        device_link_screen: Arc<dyn NativeDeviceLinkScreen>,
        verification_words_screen: Arc<dyn NativeVerificationWordsScreen>,
    ) -> Arc<Self> {
        let directory = std::path::PathBuf::from(application_support_directory);
        let (store_path, vault_bootstrap_store_path) =
            facets_runtime::device_vault_store_paths(&directory);
        Self::opened(
            &directory,
            capture_parser_directory.into(),
            move || {
                facets_runtime::PersistedRuntimeBootstrapConfig::on_device(
                    store_path.clone(),
                    vault_bootstrap_store_path.clone(),
                )
            },
            platform,
            platform_unlock_key,
            NativeScreens {
                recovery_phrase: recovery_phrase_screen,
                device_link: device_link_screen,
                verification_words: verification_words_screen,
            },
            |host| {
                facets_ipc::MembershipMutationHost::runtime(host)
                    .attach_sync_service_hooks(NativeSyncHooks(host.clone()))
            },
        )
    }

    pub async fn facets_account_receive_sync_link_callback(
        &self,
        url: String,
    ) -> Result<facets_host::SyncLinkCallback, NativeBridgeError> {
        self.run("facets_account_receive_sync_link_callback", move |host| {
            Ok(facets_host::receive_sync_link_callback(&host, &url))
        })
        .await
    }

    pub async fn facets_reminders_query_upcoming(
        &self,
        device_time_zone: String,
        device_twenty_four_hour: bool,
    ) -> Result<facets_ipc::QueryUpcomingRemindersResponseDto, NativeBridgeError> {
        self.run("facets_reminders_query_upcoming", move |host| {
            facets_host::query_upcoming_reminders(&host, &device_time_zone, device_twenty_four_hour)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn device_settings(&self) -> Result<DeviceSettingsDto, NativeBridgeError> {
        self.run("device_settings", move |host| {
            let runtime = facets_ipc::MembershipMutationHost::runtime(&host);
            runtime
                .device_settings()
                .map(DeviceSettingsDto::from)
                .map_err(|error| facets_ipc::error_from_runtime_store(runtime, error).into())
        })
        .await
    }

    pub async fn save_device_settings(
        &self,
        lock_after: DeviceLockAfterDto,
        notification_show: DeviceNotificationShowDto,
    ) -> Result<DeviceSettingsDto, NativeBridgeError> {
        self.run("save_device_settings", move |host| {
            let runtime = facets_ipc::MembershipMutationHost::runtime(&host);
            let settings = device_settings(lock_after, notification_show);
            runtime
                .save_device_settings(settings)
                .map(|()| settings.into())
                .map_err(|error| facets_ipc::error_from_runtime_store(runtime, error).into())
        })
        .await
    }

    pub async fn add_draft(&self) -> Result<Option<AddDraftDto>, NativeBridgeError> {
        self.run("add_draft", move |host| {
            let runtime = facets_ipc::MembershipMutationHost::runtime(&host);
            runtime
                .add_draft()
                .map(|draft| draft.map(AddDraftDto::from))
                .map_err(|error| facets_ipc::error_from_runtime_store(runtime, error).into())
        })
        .await
    }

    pub async fn save_add_draft(
        &self,
        draft: Option<AddDraftDto>,
    ) -> Result<(), NativeBridgeError> {
        self.run("save_add_draft", move |host| {
            let runtime = facets_ipc::MembershipMutationHost::runtime(&host);
            runtime
                .save_add_draft(draft.map(Into::into))
                .map_err(|error| facets_ipc::error_from_runtime_store(runtime, error).into())
        })
        .await
    }

    pub async fn document_editor_send(
        &self,
        command: String,
        request_json: String,
    ) -> Result<String, NativeBridgeError> {
        let unavailable = || NativeBridgeError::Refused {
            reason: facets_ipc::SpaceRefusalReasonDto::Unavailable,
        };
        let name = facets_host::DOCUMENT_EDITOR_COMMANDS
            .into_iter()
            .find(|name| *name == command)
            .ok_or_else(unavailable)?;
        self.run_async(name, move |host| async move {
            facets_host::document_editor_send(&host, name, &request_json)
                .await
                .ok_or_else(unavailable)
        })
        .await
    }

    pub async fn file_embed(
        &self,
        space_id: String,
        file_id: String,
        original: bool,
    ) -> Result<Option<FileEmbedData>, NativeBridgeError> {
        self.run("facets_documents_query_file_embeds", move |host| {
            let runtime = facets_ipc::MembershipMutationHost::runtime(&host);
            let rendition = if original {
                facets_runtime::FileEmbedRendition::Original
            } else {
                facets_runtime::FileEmbedRendition::Preview
            };
            Ok(runtime.host_handoff().and_then(|handoff| {
                let mut embed = match runtime.files().read_file_embed_bytes(
                    &space_id.into(),
                    &file_id,
                    rendition,
                ) {
                    Ok(embed) => embed,
                    Err(error) => {
                        runtime
                            .runtime_diagnostics_recorder()
                            .record_runtime_local_failure(
                                "native-embed-read",
                                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                                error.diagnostic_class(),
                                false,
                            );
                        return None;
                    }
                };
                handoff.still_live().then(|| FileEmbedData {
                    content_type: embed.content_type.to_string(),
                    bytes: std::mem::take(&mut *embed.bytes),
                })
            }))
        })
        .await
    }

    pub async fn background_sync(
        &self,
        within_ms: u64,
    ) -> Result<facets_host::BackgroundSyncOutcome, NativeBridgeError> {
        self.run_bounded_sync("background_sync", within_ms, false)
            .await
    }

    pub async fn reminder_alert_action(
        &self,
        request: facets_ipc::ReminderAlertActionRequestDto,
        within_ms: u64,
    ) -> Result<Option<facets_ipc::SpaceOperationalSurfaceCommandStatusDto>, NativeBridgeError>
    {
        self.run_async("reminder_alert_action", move |host| async move {
            Ok(facets_host::reminder_alert_action(
                &host,
                request,
                std::time::Duration::from_millis(within_ms),
            )
            .await)
        })
        .await
    }

    pub async fn alert_response(
        &self,
        action_id: String,
        device_time_zone: String,
    ) -> Result<Option<facets_ipc::AlertResponseDto>, NativeBridgeError> {
        self.run("alert_response", move |_| {
            Ok(facets_ipc::alert_response(&action_id, device_time_zone))
        })
        .await
    }

    pub async fn alert_not_applied(
        &self,
        alert_id: String,
        title: String,
        reason: String,
    ) -> Result<facets_ipc::NoticeWords, NativeBridgeError> {
        self.run("alert_not_applied", move |_| {
            Ok(facets_ipc::alert_not_applied(&alert_id, title, reason))
        })
        .await
    }

    pub async fn register_for_pushes(
        &self,
        apns_token: String,
        development: bool,
    ) -> Result<bool, NativeBridgeError> {
        self.run_async("register_for_pushes", move |host| async move {
            Ok(facets_host::register_for_pushes(&host, apns_token, development).await)
        })
        .await
    }

    pub async fn app_leaving(
        &self,
        within_ms: u64,
    ) -> Result<facets_host::BackgroundSyncOutcome, NativeBridgeError> {
        self.run_bounded_sync("app_leaving", within_ms, true).await
    }

    pub async fn app_returned(&self) -> Result<(), NativeBridgeError> {
        self.run("app_returned", move |host| {
            facets_host::app_returned(&host);
            Ok(())
        })
        .await
    }

    pub async fn cancel_account_recovery(&self) -> Result<(), NativeBridgeError> {
        self.run("cancel_account_recovery", move |host| {
            facets_host::CommandHost::unlock_orchestrator(&host).cancel_account_recovery();
            Ok(())
        })
        .await
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let runtime = facets_ipc::MembershipMutationHost::runtime(&self.host);
        if let Some(reason) = runtime.shut_down().reason {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "native-host-closed",
                    facets_runtime::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    reason,
                    false,
                );
        }
    }
}

impl FacetsHost {
    fn opened(
        directory: &std::path::Path,
        capture_parser_directory: std::path::PathBuf,
        config: impl Fn() -> facets_runtime::PersistedRuntimeBootstrapConfig + Send + Sync + 'static,
        platform: Arc<dyn NativePlatform>,
        platform_unlock_key: Arc<dyn NativePlatformUnlockKey>,
        screens: NativeScreens,
        attach_sync: impl FnOnce(&NativeHost),
    ) -> Arc<Self> {
        let (runtime, unlock) = facets_host::UnlockOrchestrator::open_device_store(
            config,
            Arc::new(ForeignPlatformUnlockKey(platform_unlock_key)),
            |_| {},
        );
        runtime
            .authority()
            .keep_background_work_behind_presentation_lock();
        let opener = platform.clone();
        facets_runtime::set_external_file_opener(move |path| {
            path.to_str()
                .is_some_and(|path| opener.open_file(path.to_owned()))
        });
        let host = NativeHost::new(
            runtime,
            platform,
            unlock,
            screens,
            directory,
            facets_ipc::CapturePreviewHost::new(capture_parser_directory),
        );
        let _entered = WORKERS.enter();
        facets_host::open_host_services(&host);
        attach_sync(&host);
        let launch = host.shared_runtime();
        tokio::spawn(async move { launch.settle_push_registration().await });
        Arc::new(Self {
            host,
            closed: AtomicBool::new(false),
        })
    }

    fn admit(&self, command: &str) -> Result<NativeHost, NativeBridgeError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(NativeBridgeError::Closed);
        }
        if facets_host::refused_while_locked(
            command,
            Some(facets_ipc::MembershipMutationHost::runtime(&self.host)),
        ) {
            return Err(NativeBridgeError::Locked);
        }
        Ok(self.host.clone())
    }

    async fn run<T: Send + 'static>(
        &self,
        command: &'static str,
        work: impl FnOnce(NativeHost) -> Result<T, NativeBridgeError> + Send + 'static,
    ) -> Result<T, NativeBridgeError> {
        let host = self.admit(command)?;
        self.joined(WORKERS.spawn_blocking(move || work(host)))
            .await
    }

    async fn run_hidden<T: DiagnosticReasonHidden + Send + 'static>(
        &self,
        command: &'static str,
        work: impl FnOnce(NativeHost) -> Result<T, NativeBridgeError> + Send + 'static,
    ) -> Result<T, NativeBridgeError> {
        self.run(command, work).await.map(T::hide_diagnostic_reason)
    }

    async fn run_async_hidden<T, Work>(
        &self,
        command: &'static str,
        work: impl FnOnce(NativeHost) -> Work,
    ) -> Result<T, NativeBridgeError>
    where
        T: DiagnosticReasonHidden + Send + 'static,
        Work: Future<Output = Result<T, NativeBridgeError>> + Send + 'static,
    {
        self.run_async(command, work)
            .await
            .map(T::hide_diagnostic_reason)
    }

    async fn run_async<T, Work>(
        &self,
        command: &'static str,
        work: impl FnOnce(NativeHost) -> Work,
    ) -> Result<T, NativeBridgeError>
    where
        T: Send + 'static,
        Work: Future<Output = Result<T, NativeBridgeError>> + Send + 'static,
    {
        let host = self.admit(command)?;
        self.joined(WORKERS.spawn(work(host))).await
    }

    async fn run_bounded_sync(
        &self,
        command: &'static str,
        within_ms: u64,
        leaving: bool,
    ) -> Result<facets_host::BackgroundSyncOutcome, NativeBridgeError> {
        self.run_async(command, move |host| async move {
            let within = std::time::Duration::from_millis(within_ms);
            Ok(if leaving {
                facets_host::app_leaving(&host, within).await
            } else {
                facets_host::background_sync(&host, within).await
            })
        })
        .await
    }
}

impl FacetsHost {
    async fn joined<T>(
        &self,
        handle: tokio::task::JoinHandle<Result<T, NativeBridgeError>>,
    ) -> Result<T, NativeBridgeError> {
        handle.await.map_err(|error| {
            native_host::recorded_join_failure(
                facets_ipc::MembershipMutationHost::runtime(&self.host),
                "native-command",
                facets_runtime::TaskFailureSite::NativeCommandTask,
                error,
            )
        })?
    }
}

pub(crate) trait DiagnosticReasonHidden {
    fn hide_diagnostic_reason(self) -> Self;
}

macro_rules! hide_diagnostic_reason {
    ($($dto:ident),* $(,)?) => {
        $(impl crate::DiagnosticReasonHidden for facets_ipc::$dto {
            fn hide_diagnostic_reason(mut self) -> Self {
                self.diagnostic_reason = None;
                self
            }
        })*
    };
}
pub(crate) use hide_diagnostic_reason;

pub(crate) fn workers() -> &'static tokio::runtime::Runtime {
    &WORKERS
}
