use crate::{CommandHost, RuntimeRefresh, ALL_RUNTIME_SURFACES};
use facets_ipc::HostRefusalReason;

pub async fn facets_vault_unlock(host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
    let response = host.unlock_orchestrator().unlock(host).await;
    host.present_and_sync_async(RuntimeRefresh::from_surfaces(ALL_RUNTIME_SURFACES))
        .await;
    response
}

pub async fn facets_account_create_unlock_key(
    host: &impl CommandHost,
) -> facets_ipc::BackendCommandDto {
    let response = host.unlock_orchestrator().create_unlock_key(host).await;
    host.present_and_sync_async(RuntimeRefresh::from_surfaces(ALL_RUNTIME_SURFACES))
        .await;
    response
}

pub fn lock_presentation_now(host: &impl CommandHost) -> facets_runtime::RuntimeCommandReport {
    host.before_presentation_lock();
    let report = host.unlock_orchestrator().lock_presentation(host.runtime());
    host.after_presentation_lock();
    report
}

pub async fn facets_vault_lock(host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
    let report = lock_presentation_now(host);
    host.present_and_sync_async(RuntimeRefresh::from_surfaces(ALL_RUNTIME_SURFACES))
        .await;
    let mut response = facets_ipc::command_from_report("vault-lock", host.runtime(), report);
    response.unavailable_reason = response.unavailable_reason.map(|reason| {
        facets_ipc::ProfileLockUnavailableReasonDto::from_str(&reason)
            .unwrap_or(facets_ipc::ProfileLockUnavailableReasonDto::Unavailable)
            .as_str()
            .to_string()
    });
    response
}

pub async fn facets_vault_recover_bootstrap(
    host: &impl CommandHost,
) -> facets_ipc::BackendCommandDto {
    let response = host.unlock_orchestrator().recover_bootstrap(host).await;
    host.present_and_sync_async(RuntimeRefresh::from_surfaces(ALL_RUNTIME_SURFACES))
        .await;
    response
}

pub async fn facets_vault_set_aside(host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
    host.unlock_orchestrator()
        .set_aside_kept_local_vault(host)
        .await
}

pub async fn facets_vault_start_over(host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
    let runtime = host.runtime();
    let report = runtime.request_start_over();
    let requested = report.status == facets_runtime::RuntimeCommandStatus::Applied;
    let response = facets_ipc::command_from_report("vault-start-over", runtime, report);
    if requested {
        host.restart();
    }
    response
}

pub async fn facets_vault_move_here(host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
    host.unlock_orchestrator()
        .move_kept_local_vault_here(host)
        .await
}

const RECOVER: &str = "vault-recover-bootstrap";
const RECOVERY_DISMISSED: &str = "recovery-phrase-restore-dismissed";
const RECOVERY_BROWSER: facets_runtime::RuntimeDiagnosticErrorClass =
    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_BROWSER_OPEN;

type DeviceStoreConfig =
    std::sync::Arc<dyn Fn() -> facets_runtime::PersistedRuntimeBootstrapConfig + Send + Sync>;

#[derive(Clone)]
pub(crate) struct UnopenableLocalVault(DeviceStoreConfig);

impl UnopenableLocalVault {
    fn config(&self) -> facets_runtime::PersistedRuntimeBootstrapConfig {
        (self.0)()
    }
}

impl crate::UnlockOrchestrator {
    pub fn open_device_store(
        config: impl Fn() -> facets_runtime::PersistedRuntimeBootstrapConfig + Send + Sync + 'static,
        key: std::sync::Arc<dyn crate::PlatformUnlockKey>,
        refused: impl FnOnce(&facets_runtime::PersistedRuntimeBootstrapError),
    ) -> (facets_runtime::FacetsRuntime, Self) {
        let config: DeviceStoreConfig = std::sync::Arc::new(config);
        match facets_runtime::FacetsRuntime::locked_with_persisted_store(config()) {
            Ok(runtime) => (runtime, Self::new(Some(key))),
            Err(error) => {
                refused(&error);
                let kept = error
                    .local_vault_kept_on_this_device()
                    .then(|| UnopenableLocalVault(config));
                (
                    facets_runtime::FacetsRuntime::unavailable_at_startup(error.reason()),
                    Self::new(kept.is_some().then_some(key)).with_unopenable_local_vault(kept),
                )
            }
        }
    }
}

enum KeptVaultRefusal {
    Bootstrap(facets_runtime::PersistedRuntimeBootstrapError),
    Unavailable(&'static str),
}

impl From<facets_runtime::PersistedRuntimeBootstrapError> for KeptVaultRefusal {
    fn from(error: facets_runtime::PersistedRuntimeBootstrapError) -> Self {
        Self::Bootstrap(error)
    }
}

impl crate::UnlockOrchestrator {
    async fn set_aside_kept_local_vault(
        &self,
        host: &impl CommandHost,
    ) -> facets_ipc::BackendCommandDto {
        self.change_unopenable_local_vault(host, "vault-set-aside", |local_vault| {
            let root = local_vault
                .config()
                .kept_vaults_root()
                .ok_or(KeptVaultRefusal::Unavailable("local-store-path-invalid"))?;
            facets_runtime::FacetsRuntime::set_aside_kept_local_vault(local_vault.config(), &root)?;
            Ok(())
        })
        .await
    }

    async fn move_kept_local_vault_here(
        &self,
        host: &impl CommandHost,
    ) -> facets_ipc::BackendCommandDto {
        self.change_unopenable_local_vault(host, "vault-move-here", |local_vault| {
            let root = local_vault
                .config()
                .kept_vaults_root()
                .ok_or(KeptVaultRefusal::Unavailable("local-store-path-invalid"))?;
            Ok(
                facets_runtime::FacetsRuntime::begin_kept_local_vault_transfer(
                    local_vault.config(),
                    &root,
                )?,
            )
        })
        .await
    }

    async fn change_unopenable_local_vault(
        &self,
        host: &impl CommandHost,
        command: &'static str,
        change: impl FnOnce(&UnopenableLocalVault) -> Result<(), KeptVaultRefusal>,
    ) -> facets_ipc::BackendCommandDto {
        let runtime = host.runtime();
        let _transition_guard = self.transition_gate().lock().await;
        let Some(local_vault) = self.unopenable_local_vault() else {
            return facets_ipc::unavailable_command(command, runtime, "local-vault-openable");
        };
        match change(local_vault) {
            Ok(())
            | Err(KeptVaultRefusal::Bootstrap(
                facets_runtime::PersistedRuntimeBootstrapError::LocalVaultOpenable,
            )) => {
                host.restart();
                facets_ipc::command_from_report(
                    command,
                    runtime,
                    facets_runtime::RuntimeCommandReport::applied(runtime.authority().state()),
                )
            }
            Err(KeptVaultRefusal::Bootstrap(error)) => {
                error.record_local_cause(&runtime.runtime_diagnostics_recorder());
                facets_ipc::unavailable_command(command, runtime, error.reason())
            }
            Err(KeptVaultRefusal::Unavailable(reason)) => {
                facets_ipc::unavailable_command(command, runtime, reason)
            }
        }
    }

    async fn recover_bootstrap(&self, host: &impl CommandHost) -> facets_ipc::BackendCommandDto {
        let runtime = host.runtime();
        let _transition_guard = self.transition_gate().lock().await;
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return facets_ipc::unavailable_command(RECOVER, runtime, reason);
        }
        if let Err(reason) = self.ensure_process_exit_not_pending() {
            return facets_ipc::unavailable_command(RECOVER, runtime, reason.as_str());
        }
        let clean_device_recovery = match self.prepare_clean_device_account_recovery(host).await {
            Ok(clean_device_recovery) => clean_device_recovery,
            Err(reason) => return facets_ipc::unavailable_command(RECOVER, runtime, reason),
        };
        let result = self.restore_with_recovery_phrase(host).await;
        if clean_device_recovery && result.status != facets_ipc::BackendCommandStatusDto::Applied {
            if let Err(error) = runtime.account().discard_account_recovery_attempt() {
                return facets_ipc::unavailable_command(RECOVER, runtime, error.reason());
            }
        }
        result
    }

    fn prepare_clean_device_account_recovery<'a>(
        &'a self,
        host: &'a impl CommandHost,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, &'static str>> + Send + 'a>>
    {
        Box::pin(async move {
            let runtime = host.runtime();
            match runtime.account().query_locked_bootstrap_status().lifecycle {
                facets_runtime::RuntimeLockedBootstrapLifecycle::Uninitialized
                | facets_runtime::RuntimeLockedBootstrapLifecycle::TransferPending => {}
                facets_runtime::RuntimeLockedBootstrapLifecycle::RecoveryPending => {
                    runtime
                        .account()
                        .discard_account_recovery_attempt()
                        .map_err(|error| error.reason())?;
                }
                _ => return Ok(false),
            }
            let since = self.account_recovery_epoch();
            let session = facets_runtime::RuntimeAccountRecoveryLinkSession::create(None)
                .map_err(|error| error.reason())?;
            if !host.open_sign_in(session.website_url(), session.callback_uri()) {
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        RECOVERY_BROWSER.as_str(),
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        RECOVERY_BROWSER,
                        false,
                    );
                return Err("external-browser-unavailable");
            }
            loop {
                if let Err(class) = self.ensure_process_exit_not_pending() {
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            "native-account-ceremony",
                            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                            class,
                            false,
                        );
                    return Err("process-exit-pending");
                }
                let Some(polled) = self
                    .unless_account_recovery_cancelled(
                        since,
                        runtime
                            .account()
                            .poll_account_recovery_link_and_prepare(&session),
                    )
                    .await
                else {
                    return Err(RECOVERY_DISMISSED);
                };
                match polled {
                    Ok(facets_runtime::RuntimeAccountRecoveryPrepareStatus::Pending) => {}
                    Ok(facets_runtime::RuntimeAccountRecoveryPrepareStatus::Prepared) => {
                        return Ok(true)
                    }
                    Err(error) if error.retryable() => {}
                    Err(error) => return Err(error.reason()),
                }
                let pause = facets_clock_entropy::sleep(std::time::Duration::from_millis(750));
                if self
                    .unless_account_recovery_cancelled(since, pause)
                    .await
                    .is_none()
                {
                    return Err(RECOVERY_DISMISSED);
                }
            }
        })
    }

    fn restore_with_recovery_phrase<'a>(
        &'a self,
        host: &'a impl CommandHost,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = facets_ipc::BackendCommandDto> + Send + 'a>,
    > {
        Box::pin(async move {
            let runtime = host.runtime();
            let unavailable =
                |reason: &'static str| facets_ipc::unavailable_command(RECOVER, runtime, reason);
            let words: std::sync::Arc<dyn crate::EnteredRecoveryPhrase> = match host
                .enter_recovery_phrase(crate::RecoveryPhraseEntryPurpose::AccountRecovery)
                .await
            {
                Ok(Some(words)) => words.into(),
                Ok(None) => return unavailable(RECOVERY_DISMISSED),
                Err(reason) => return unavailable(reason),
            };
            let checked = std::sync::Arc::clone(&words);
            match crate::run_runtime(host, move |runtime| {
                crate::with_entered_words(checked.as_ref(), |words| {
                    runtime
                        .runtime_authority()
                        .validate_vault_recovery_bootstrap(words)
                })
            })
            .await
            {
                Ok(Ok(report))
                    if report.status == facets_runtime::RuntimeCommandStatus::Applied => {}
                Ok(Ok(report)) => return facets_ipc::command_from_report(RECOVER, runtime, report),
                Ok(Err(reason)) | Err(reason) => return unavailable(reason),
            }
            if let Some(reason) = runtime.authority().startup_unavailable_reason() {
                return unavailable(reason);
            }
            let request = match crate::with_entered_words(words.as_ref(), |_| {
                runtime
                    .account()
                    .recovery_platform_unlock_key_create_request()
            }) {
                Ok(Ok(request)) => request,
                Ok(Err(report)) => {
                    return facets_ipc::command_from_report(RECOVER, runtime, report)
                }
                Err(reason) => return unavailable(reason),
            };
            let (request, response) = match self.spawn_unlock_key_creation(host, request).await {
                Ok(created) => created,
                Err(reason) => return unavailable(reason),
            };
            let entered = std::sync::Arc::clone(&words);
            let result = match crate::run_runtime(host, move |runtime| {
                crate::with_entered_words(entered.as_ref(), |words| {
                    match runtime
                        .account()
                        .recovery_bootstrap_input_from_unlock_key_response(
                            words, request, &response,
                        ) {
                        Ok(input) => facets_ipc::vault_recover_bootstrap(runtime, input),
                        Err(report) => facets_ipc::command_from_report(RECOVER, runtime, report),
                    }
                })
            })
            .await
            {
                Ok(Ok(command)) => command,
                Ok(Err(reason)) | Err(reason) => unavailable(reason),
            };
            if crate::with_entered_words(words.as_ref(), |_| ()).is_err() {
                return unavailable("native-recovery-phrase-unavailable");
            }
            result
        })
    }
}
