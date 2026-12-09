use crate::unlock::run_runtime;
use crate::{CommandHost, UnlockOrchestrator};
use facets_ipc::{
    command_from_report, unavailable_command, BackendCommandDto, BackendCommandStatusDto,
};
use facets_runtime::{RuntimeDiagnosticErrorClass as Class, Zeroizing};

pub enum DeviceLinkCodeEntry {
    Entered(Zeroizing<String>),
    Closed,
    Failed(&'static str),
}

pub trait DeviceLinkScreen: Send + Sync {
    fn read_code(&self, expires_at_unix_ms: u64) -> DeviceLinkCodeEntry;

    fn show_code(&self, code_text: &str, expires_at_unix_ms: u64) -> DeviceLinkCodeEntry;

    fn close_code(&self);
}

const COMMAND: &str = "vault-link-this-device";
const CODE_LIFETIME_MS: u64 = 10 * 60 * 1000;
const LINK_POLL: std::time::Duration = std::time::Duration::from_millis(750);
const WORKER: Class = Class::NATIVE_DEVICE_LINK_WORKER;

async fn run_screen(
    host: &impl CommandHost,
    work: impl FnOnce() -> DeviceLinkCodeEntry + Send + 'static,
) -> DeviceLinkCodeEntry {
    host.run_blocking(
        WORKER.as_str(),
        facets_runtime::TaskFailureSite::NativeDeviceLinkTask,
        move |_host| work(),
    )
    .await
    .unwrap_or_else(|_recorded| {
        host.runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                WORKER.as_str(),
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                WORKER,
                false,
            );
        DeviceLinkCodeEntry::Failed("native-device-link-task-unavailable")
    })
}

pub async fn facets_account_add_device(
    host: &impl CommandHost,
) -> facets_ipc::AccountDeviceMutationResultDto {
    let response = facets_ipc::AccountDeviceMutationResultDto::of(
        host.unlock_orchestrator()
            .add_device(host, host.device_link_screen())
            .await,
    );
    if response.status == BackendCommandStatusDto::Applied {
        crate::refresh_only(host, [facets_ipc::AppRuntimeSurfaceDto::AccountSettings]);
    }
    response
}

pub async fn facets_vault_link_this_device(
    host: &impl CommandHost,
) -> facets_ipc::AccountDeviceMutationResultDto {
    let response = host
        .unlock_orchestrator()
        .link_this_device(host, host.device_link_screen())
        .await;
    host.present_and_sync_async(crate::RuntimeRefresh::from_surfaces(
        crate::ALL_RUNTIME_SURFACES,
    ))
    .await;
    facets_ipc::AccountDeviceMutationResultDto::from_command(&response)
}

impl UnlockOrchestrator {
    pub async fn add_device(
        &self,
        host: &impl CommandHost,
        screen: impl DeviceLinkScreen + 'static,
    ) -> Result<(), facets_runtime::RuntimeDeviceLinkFailure> {
        let account = host.runtime().account();
        let code = account.begin_adding_device()?;
        let screen = std::sync::Arc::new(screen);
        let shown = std::sync::Arc::clone(&screen);
        let text = Zeroizing::new(code.text);
        let expires_at_unix_ms = code.expires_at_unix_ms;
        let window = run_screen(host, move || shown.show_code(&text, expires_at_unix_ms));
        let sent = tokio::select! {
            sent = async {
                account.wait_for_device_link_reply().await?;
                let (request, response) = self
                    .capture_fresh_proof(host, facets_runtime::RuntimePlatformUnlockPurpose::AddDevice)
                    .await
                    .map_err(|reason| {
                        facets_runtime::RuntimeDeviceLinkFailure::from_reason(reason)
                            .unwrap_or(facets_runtime::RuntimeDeviceLinkFailure::Cancelled)
                    })?;
                account.send_device_link_payload(request, &response).await
            } => sent,
            closed = window => Err(shown_code_refusal(closed)),
            () = code_expiry(expires_at_unix_ms) => Err(facets_runtime::RuntimeDeviceLinkFailure::CodeExpired),
        };
        if sent.is_err() {
            account.cancel_adding_device()?;
        }
        screen.close_code();
        sent
    }

    pub async fn link_this_device(
        &self,
        host: &impl CommandHost,
        screen: impl DeviceLinkScreen + 'static,
    ) -> BackendCommandDto {
        let runtime = host.runtime();
        let _transition_guard = self.transition_gate().lock().await;
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return unavailable_command(COMMAND, runtime, reason);
        }
        if let Err(reason) = self.ensure_process_exit_not_pending() {
            return unavailable_command(COMMAND, runtime, reason.as_str());
        }
        let result = self.receive_device_link(host, screen).await;
        if result.status != BackendCommandStatusDto::Applied {
            if let Err(failure) = runtime.account().cancel_linking_this_device() {
                return unavailable_command(COMMAND, runtime, failure.reason());
            }
        }
        result
    }

    async fn receive_device_link(
        &self,
        host: &impl CommandHost,
        screen: impl DeviceLinkScreen + 'static,
    ) -> BackendCommandDto {
        let runtime = host.runtime();
        match runtime.account().query_locked_bootstrap_status().lifecycle {
            facets_runtime::RuntimeLockedBootstrapLifecycle::Uninitialized => {}
            facets_runtime::RuntimeLockedBootstrapLifecycle::RecoveryPending => {
                if let Err(error) = runtime.account().discard_account_recovery_attempt() {
                    return unavailable_command(COMMAND, runtime, error.reason());
                }
            }
            _ => return unavailable_command(COMMAND, runtime, "device-link-not-a-new-device"),
        }
        let since = self.account_recovery_epoch();
        let expires_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .map_or(0, |now| now.saturating_add(CODE_LIFETIME_MS));
        let screen = std::sync::Arc::new(screen);
        let reader = std::sync::Arc::clone(&screen);
        let entry = self
            .unless_account_recovery_cancelled(since, async {
                tokio::select! {
                    entry = run_screen(host, move || reader.read_code(expires_at_unix_ms)) => entry,
                    () = code_expiry(expires_at_unix_ms) => {
                        screen.close_code();
                        DeviceLinkCodeEntry::Failed("device-link-expired")
                    }
                }
            })
            .await
            .unwrap_or_else(|| {
                screen.close_code();
                DeviceLinkCodeEntry::Closed
            });
        let code_text = match entry {
            DeviceLinkCodeEntry::Entered(text) => text,
            DeviceLinkCodeEntry::Closed => {
                return unavailable_command(COMMAND, runtime, "device-link-cancelled")
            }
            DeviceLinkCodeEntry::Failed(reason) => {
                return unavailable_command(COMMAND, runtime, reason)
            }
        };
        let mut answered = false;
        loop {
            if let Err(reason) = self.ensure_process_exit_not_pending() {
                return unavailable_command(COMMAND, runtime, reason.as_str());
            }
            let account = runtime.account();
            let received = if answered {
                account.receive_device_link_payload().await
            } else {
                account
                    .begin_linking_this_device(&code_text)
                    .await
                    .map(|()| false)
            };
            match received {
                Ok(true) => break,
                Ok(false) => answered = true,
                Err(facets_runtime::RuntimeDeviceLinkFailure::Offline) => {}
                Err(failure) => return unavailable_command(COMMAND, runtime, failure.reason()),
            }
            facets_clock_entropy::sleep(LINK_POLL).await;
        }
        let request = match runtime
            .account()
            .recovery_platform_unlock_key_create_request()
        {
            Ok(request) => request,
            Err(report) => return command_from_report(COMMAND, runtime, report),
        };
        let (request, response) = match self.spawn_unlock_key_creation(host, request).await {
            Ok(created) => created,
            Err(error) => return unavailable_command(COMMAND, runtime, error),
        };
        loop {
            if let Err(reason) = self.ensure_process_exit_not_pending() {
                return unavailable_command(COMMAND, runtime, reason.as_str());
            }
            match runtime.account().redeem_device_link_grant(&request).await {
                Ok(()) => break,
                Err(facets_runtime::RuntimeDeviceLinkFailure::Offline) => {}
                Err(failure) => return unavailable_command(COMMAND, runtime, failure.reason()),
            }
            facets_clock_entropy::sleep(LINK_POLL).await;
        }
        run_runtime(host, move |runtime| {
            let installed = match runtime
                .account()
                .device_link_bootstrap_input_from_unlock_key_response(request, &response)
            {
                Ok(input) => facets_ipc::vault_recover_bootstrap(runtime, input),
                Err(report) => return command_from_report(COMMAND, runtime, report),
            };
            if installed.status == BackendCommandStatusDto::Applied {
                if let Err(report) = runtime.account().finish_linking_this_device() {
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            COMMAND,
                            facets_runtime::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            report.reason.unwrap_or(Class::DEVICE_LINK_MESSAGE_REFUSED),
                            false,
                        );
                }
            }
            installed
        })
        .await
        .unwrap_or_else(|reason| unavailable_command(COMMAND, runtime, reason))
    }
}

async fn code_expiry(expires_at_unix_ms: u64) {
    let remaining = facets_clock_entropy::positive_unix_time_ms()
        .map_or(0, |now| expires_at_unix_ms.saturating_sub(now));
    facets_clock_entropy::sleep(std::time::Duration::from_millis(remaining)).await;
}

fn shown_code_refusal(closed: DeviceLinkCodeEntry) -> facets_runtime::RuntimeDeviceLinkFailure {
    match closed {
        DeviceLinkCodeEntry::Failed("device-link-expired") => {
            facets_runtime::RuntimeDeviceLinkFailure::CodeExpired
        }
        DeviceLinkCodeEntry::Closed => facets_runtime::RuntimeDeviceLinkFailure::Cancelled,
        DeviceLinkCodeEntry::Entered(_) | DeviceLinkCodeEntry::Failed(_) => {
            facets_runtime::RuntimeDeviceLinkFailure::Unavailable(
                Class::DEVICE_LINK_WINDOW_UNAVAILABLE,
            )
        }
    }
}
