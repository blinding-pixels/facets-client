use crate::unlock::{command_report_reason, run_runtime};
use crate::{CommandHost, UnlockOrchestrator};
use facets_ipc::RecoveryPhraseFlowResultDto;
use facets_runtime::{
    FacetsRuntime, LocalRuntimeState, RuntimeCommandStatus, RuntimeDiagnosticErrorClass as Class,
    RuntimeDiagnosticStage as Stage, RuntimePlatformUnlockPurpose, RuntimeRecoveryPhraseFreshProof,
    RuntimeRecoveryPhraseNativeDisplay, Zeroizing,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryPhraseEntryPurpose {
    AccountRecovery,
    BackupSave,
    BackupRestore,
    AccountDeletion,
}

pub trait EnteredRecoveryPhrase: Send + Sync {
    fn with_words(
        &self,
        use_words: &mut dyn FnMut(&[(usize, Zeroizing<String>)]),
    ) -> Result<(), &'static str>;
}

pub type RecoveryPhraseEntry = Result<Option<Box<dyn EnteredRecoveryPhrase>>, &'static str>;

pub(crate) fn with_entered_words<R>(
    entered: &dyn EnteredRecoveryPhrase,
    operation: impl FnOnce(&[(usize, Zeroizing<String>)]) -> R,
) -> Result<R, &'static str> {
    let mut operation = Some(operation);
    let mut result = None;
    entered.with_words(&mut |words| result = operation.take().map(|operation| operation(words)))?;
    result.ok_or(Class::NATIVE_RECOVERY_PHRASE_UNAVAILABLE.as_str())
}

pub trait RecoveryPhraseScreen: Send + 'static {
    fn claim(&mut self) -> Result<(), &'static str>;

    fn while_claimed<R>(&self, work: impl FnOnce() -> R) -> Result<R, &'static str>;

    fn show(&mut self, display: RuntimeRecoveryPhraseNativeDisplay) -> RecoveryPhraseEntry;
}

pub async fn facets_account_reveal_recovery_phrase(
    host: &impl CommandHost,
) -> facets_ipc::RecoveryPhraseFlowResultDto {
    let response = host
        .unlock_orchestrator()
        .reveal_recovery_phrase(host, host.recovery_phrase_screen())
        .await;
    host.present_and_sync_async(crate::RuntimeRefresh::from_surfaces(
        crate::ALL_RUNTIME_SURFACES,
    ))
    .await;
    response
}

type Shown = Result<(u64, Option<Box<dyn EnteredRecoveryPhrase>>), &'static str>;

impl UnlockOrchestrator {
    pub fn reveal_recovery_phrase<'a>(
        &'a self,
        host: &'a impl CommandHost,
        mut screen: impl RecoveryPhraseScreen,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = RecoveryPhraseFlowResultDto> + Send + 'a>>
    {
        Box::pin(async move {
            let runtime = host.runtime();
            let folder = host.diagnostics_folder();
            let transition = move |stage: Stage, status: &'static str| {
                crate::diagnostics::record_native_account_ceremony_transition(
                    folder.as_deref(),
                    stage,
                    status,
                )
            };
            transition(Stage::TRANSITION_GATE_REQUESTED, "started");
            let _transition_guard = self.transition_gate().lock().await;
            if let Err(reason) = self.ensure_process_exit_not_pending() {
                return failed(runtime, reason.as_str());
            }
            transition(Stage::TRANSITION_GATE_ACQUIRED, "completed");
            let fresh_proof = match self.capture_recovery_phrase_fresh_proof(host).await {
                Ok(proof) => proof,
                Err(reason) => return failed(runtime, reason),
            };
            transition(Stage::FRESHNESS_PROOF_READY, "completed");
            if let Err(reason) = screen.claim() {
                return failed(runtime, reason);
            }
            transition(Stage::WINDOW_WORKER_DISPATCHED, "started");
            let shown = run_runtime(host, move |runtime| {
                let shown = show_on_screen(runtime, &mut screen, fresh_proof, transition);
                (screen, shown)
            })
            .await;
            let (_screen, display_session_id, words) = match shown {
                Ok((screen, Ok((display_session_id, Some(words))))) => {
                    (screen, display_session_id, words)
                }
                Ok((_screen, Ok((_, None)))) => {
                    return facets_ipc::recovery_phrase_flow_result(
                        runtime,
                        facets_ipc::RecoveryPhraseFlowStatusDto::Dismissed,
                        None,
                    )
                }
                Ok((_screen, Err(reason))) => return failed(runtime, reason),
                Err(reason) => {
                    let _ = reason;
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            "native-account-ceremony",
                            Stage::DESKTOP_TASK,
                            Class::NATIVE_RECOVERY_REVEAL_WORKER,
                            false,
                        );
                    return failed(runtime, "native-recovery-phrase-unavailable");
                }
            };
            let confirmation = run_runtime(host, move |runtime| {
                with_entered_words(words.as_ref(), |words| {
                    runtime
                        .account()
                        .confirm_native_recovery_phrase_display_session(display_session_id, words)
                })
            })
            .await
            .and_then(|confirmation| confirmation);
            finish_recovery_phrase_confirmation(runtime, display_session_id, confirmation)
        })
    }

    async fn capture_recovery_phrase_fresh_proof(
        &self,
        host: &impl CommandHost,
    ) -> Result<RuntimeRecoveryPhraseFreshProof, &'static str> {
        let runtime = host.runtime();
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return Err(reason);
        }
        self.require_platform_unlock_key(runtime)?;
        if runtime.authority().state() == LocalRuntimeState::Locked {
            let request = runtime
                .account()
                .platform_unlock_unwrap_request()
                .map_err(command_report_reason)?;
            let (request, response) = self.spawn_unlock_key_unwrap(host, request).await?;
            self.ensure_process_exit_not_pending()
                .map_err(Class::as_str)?;
            let unlock = run_runtime(host, move |runtime| {
                runtime
                    .account()
                    .vault_unlock_with_platform_unlock_response(&request, &response)
            })
            .await?;
            if unlock.status != RuntimeCommandStatus::Applied {
                return Err(unlock
                    .reason
                    .unwrap_or(Class::LOCAL_UNLOCK_REQUIRED)
                    .as_str());
            }
        }
        let (request, response) = self
            .capture_fresh_proof(host, RuntimePlatformUnlockPurpose::RevealRecoveryPhrase)
            .await?;
        self.ensure_process_exit_not_pending()
            .map_err(Class::as_str)?;
        runtime
            .account()
            .recovery_phrase_fresh_proof_from_platform_unlock_response(request, &response)
            .map_err(command_report_reason)
    }

    pub(crate) async fn account_deletion_recovery_phrase_proof(
        &self,
        host: &impl CommandHost,
        client_mutation_id: &str,
    ) -> Result<Option<RuntimeRecoveryPhraseFreshProof>, &'static str> {
        let Some(words) = host
            .enter_recovery_phrase(RecoveryPhraseEntryPurpose::AccountDeletion)
            .await?
        else {
            return Ok(None);
        };
        self.ensure_process_exit_not_pending()
            .map_err(Class::as_str)?;
        let runtime = host.runtime();
        let challenge = runtime
            .account()
            .prepare_account_delete_fresh_proof(client_mutation_id)
            .map_err(command_report_reason)?;
        with_entered_words(words.as_ref(), |words| {
            runtime
                .account()
                .account_deletion_fresh_proof_from_recovery_phrase(challenge, words)
        })?
        .map(Some)
        .map_err(command_report_reason)
    }
}

fn show_on_screen(
    runtime: &FacetsRuntime,
    screen: &mut impl RecoveryPhraseScreen,
    fresh_proof: RuntimeRecoveryPhraseFreshProof,
    transition: impl Fn(Stage, &'static str),
) -> Shown {
    let display = screen
        .while_claimed(|| {
            runtime
                .account()
                .reveal_recovery_phrase_for_native_display(fresh_proof)
        })?
        .map_err(command_report_reason)?;
    transition(Stage::VAULT_MATERIAL_READY, "completed");
    let display_session_id = display.display_session_id;
    let mut session = RecoveryDisplaySessionGuard::new(runtime, display_session_id);
    let words = screen.show(display)?;
    if words.is_some() {
        session.disarm();
    }
    Ok((display_session_id, words))
}

fn failed(runtime: &FacetsRuntime, reason: &'static str) -> RecoveryPhraseFlowResultDto {
    facets_ipc::recovery_phrase_flow_result(
        runtime,
        facets_ipc::RecoveryPhraseFlowStatusDto::Failed,
        Some(reason),
    )
}

struct RecoveryDisplaySessionGuard<'a> {
    runtime: &'a FacetsRuntime,
    display_session_id: u64,
    armed: bool,
}

impl<'a> RecoveryDisplaySessionGuard<'a> {
    fn new(runtime: &'a FacetsRuntime, display_session_id: u64) -> Self {
        Self {
            runtime,
            display_session_id,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for RecoveryDisplaySessionGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.runtime
                .account()
                .dismiss_recovery_phrase_display_session(self.display_session_id);
        }
    }
}

fn finish_recovery_phrase_confirmation(
    runtime: &FacetsRuntime,
    display_session_id: u64,
    confirmation: Result<facets_runtime::RuntimeCommandReport, &'static str>,
) -> facets_ipc::RecoveryPhraseFlowResultDto {
    if confirmation.as_ref().is_ok_and(|report| {
        report.status == RuntimeCommandStatus::Applied
            && !runtime
                .account()
                .recovery_phrase_display_session_is_active(display_session_id)
    }) {
        return facets_ipc::recovery_phrase_flow_result(
            runtime,
            facets_ipc::RecoveryPhraseFlowStatusDto::Confirmed,
            None,
        );
    }

    let failure_reason = match confirmation {
        Ok(report) => report.reason.map(Class::as_str),
        Err(reason) => Some(reason),
    };
    let cleanup = runtime
        .account()
        .dismiss_recovery_phrase_display_session(display_session_id);
    facets_ipc::recovery_phrase_confirmation_failed_result(
        runtime,
        cleanup
            .reason
            .map(Class::as_str)
            .or(failure_reason)
            .unwrap_or(Class::NATIVE_RECOVERY_PHRASE_UNAVAILABLE.as_str()),
    )
}

#[cfg(test)]
#[path = "recovery_phrase_tests.rs"]
mod tests;
