use crate::unlock_failure_projection::{
    native_platform_unlock_failure_diagnostic_class, platform_unlock_error_reason,
};
use crate::CommandHost;
use facets_ipc::{command_from_report, unavailable_command, BackendCommandDto};
use facets_runtime::{
    FacetsRuntime, RuntimeDiagnosticErrorClass as Class, RuntimeDiagnosticStage,
    RuntimePlatformUnlockKeyCreateRequest, RuntimePlatformUnlockKeyPort,
    RuntimePlatformUnlockProofRequest, RuntimePlatformUnlockPurpose,
    RuntimePlatformUnlockUnwrapRequest, Zeroizing,
};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum PlatformUnlockOperation {
    Create,
    Unwrap,
    SignChallenge,
    DiscardAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformUnlockTransportFailure {
    RequestInvalid,
    NoResponse,
    UnsupportedPlatform,
}

pub trait PlatformUnlockKey: Send + Sync {
    fn perform(
        &self,
        operation: PlatformUnlockOperation,
        request_json: &str,
        cancel_epoch: u64,
    ) -> Result<Zeroizing<Vec<u8>>, PlatformUnlockTransportFailure>;

    fn cancel_before(&self, cancel_epoch: u64);
}

pub unsafe fn take_platform_unlock_response(
    raw: *mut std::ffi::c_char,
    release: impl FnOnce(*mut std::ffi::c_char),
) -> Option<Zeroizing<Vec<u8>>> {
    use facets_runtime::Zeroize;
    let raw = std::ptr::NonNull::new(raw)?;
    let length = unsafe { std::ffi::CStr::from_ptr(raw.as_ptr()) }.count_bytes();
    let original = unsafe { std::slice::from_raw_parts_mut(raw.as_ptr().cast::<u8>(), length + 1) };
    let response = Zeroizing::new(original[..length].to_vec());
    original.zeroize();
    release(raw.as_ptr());
    Some(response)
}

#[derive(serde::Deserialize)]
pub(crate) struct PlatformUnlockErrorPayload {
    pub(crate) stage: String,
    pub(crate) domain: Option<String>,
    pub(crate) code: Option<i32>,
}

#[derive(serde::Deserialize)]
struct PlatformUnlockOutcome {
    status: String,
    error: Option<PlatformUnlockErrorPayload>,
}

const LOCK_CANCELLED_REASON: &str = "platform-unlock-cancelled";
const NO_PROCESS_EXIT: u8 = 0;
const QUIT_PROCESS_EXIT: u8 = 1;
const SESSION_ENDING_PROCESS_EXIT: u8 = 2;

type PlatformUnlockOutcomeBytes = Result<Zeroizing<Vec<u8>>, &'static str>;

struct CeremonyRefusal(&'static str);

pub fn platform_unlock_prompt_reason(purpose: RuntimePlatformUnlockPurpose) -> &'static str {
    match purpose {
        RuntimePlatformUnlockPurpose::VaultUnlock
        | RuntimePlatformUnlockPurpose::PresentationUnlock => "unlock your data",
        RuntimePlatformUnlockPurpose::RevealRecoveryPhrase => "show your recovery phrase",
        RuntimePlatformUnlockPurpose::DeleteSpace => "delete this Space for everyone",
        RuntimePlatformUnlockPurpose::DeleteAccount => "delete your account",
        RuntimePlatformUnlockPurpose::ConfirmVerification => "confirm this verification",
        RuntimePlatformUnlockPurpose::AddDevice => "add a device to your account",
    }
}

pub struct PlatformUnlockCeremony {
    key: Arc<dyn PlatformUnlockKey>,
    cancel_epoch: u64,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
}

impl std::fmt::Debug for PlatformUnlockCeremony {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("PlatformUnlockCeremony")
    }
}

impl PlatformUnlockCeremony {
    fn run(
        &self,
        request: &serde_json::Value,
        operation: PlatformUnlockOperation,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> PlatformUnlockOutcomeBytes {
        let record = |class: Class| {
            diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                RuntimeDiagnosticStage::ACCOUNT_AUTH,
                class,
                false,
            )
        };
        let response_bytes = self
            .key
            .perform(operation, &request.to_string(), self.cancel_epoch)
            .map_err(|failure| match failure {
                PlatformUnlockTransportFailure::RequestInvalid => {
                    record(Class::NATIVE_UNLOCK_REQUEST_INTERIOR_NUL);
                    "platform-unlock-config-error"
                }
                PlatformUnlockTransportFailure::NoResponse => {
                    record(Class::NATIVE_UNLOCK_NULL_RESPONSE);
                    "platform-unlock-unavailable"
                }
                PlatformUnlockTransportFailure::UnsupportedPlatform => {
                    record(Class::NATIVE_UNLOCK_UNSUPPORTED_OS);
                    "platform-unlock-unsupported-os"
                }
            })?;
        let decoded =
            serde_json::from_slice::<PlatformUnlockOutcome>(&response_bytes).map_err(|error| {
                record(
                    facets_runtime::JsonFailureSite::NativeUnlockResponse.class(error.classify()),
                );
                "platform-unlock-response-invalid"
            })?;
        if decoded.status == "ok" {
            return Ok(response_bytes);
        }
        let (class, _) =
            native_platform_unlock_failure_diagnostic_class(decoded.error.as_ref(), operation);
        record(class);
        Err(platform_unlock_error_reason(
            decoded.error.as_ref(),
            operation,
        ))
    }
}

impl RuntimePlatformUnlockKeyPort for PlatformUnlockCeremony {
    fn create_platform_unlock_key(
        &self,
        request: &RuntimePlatformUnlockKeyCreateRequest,
    ) -> Result<Zeroizing<Vec<u8>>, &'static str> {
        let payload = match request.android_wrap_secret_base64() {
            Some(wrap_secret_base64) => serde_json::json!({
                "keyId": request.created_key_id(),
                "wrapSecretBase64": wrap_secret_base64.as_str(),
                "reason": "create your Facets unlock key",
            }),
            None => serde_json::json!({ "keyId": request.created_key_id() }),
        };
        self.run(&payload, PlatformUnlockOperation::Create, &self.diagnostics)
    }

    fn unwrap_with_platform_unlock_key(
        &self,
        request: &RuntimePlatformUnlockUnwrapRequest,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> Result<Zeroizing<Vec<u8>>, &'static str> {
        let reason = platform_unlock_prompt_reason(RuntimePlatformUnlockPurpose::VaultUnlock);
        let payload = match request.wrap_peer().android_envelope() {
            Some(envelope) => serde_json::json!({
                "keyId": envelope.key_id,
                "ivBase64": envelope.iv_base64,
                "ciphertextBase64": envelope.ciphertext_base64,
                "reason": reason,
            }),
            None => serde_json::json!({
                "keyId": request.wrap_key_id(),
                "peerPublicKeyBase64": request.peer_public_key_base64(),
                "reason": reason,
            }),
        };
        self.run(&payload, PlatformUnlockOperation::Unwrap, diagnostics)
    }

    fn sign_platform_unlock_challenge(
        &self,
        request: &RuntimePlatformUnlockProofRequest,
    ) -> Result<Zeroizing<Vec<u8>>, &'static str> {
        self.run(
            &serde_json::json!({
                "keyId": request.challenge_key_id(),
                "challengeBase64": request.challenge_base64(),
                "reason": platform_unlock_prompt_reason(request.purpose()),
            }),
            PlatformUnlockOperation::SignChallenge,
            &self.diagnostics,
        )
    }
}

#[derive(Clone, Default)]
pub struct UnlockOrchestrator {
    key: Option<Arc<dyn PlatformUnlockKey>>,
    unopenable_local_vault: Option<crate::UnopenableLocalVault>,
    transition_gate: Arc<tokio::sync::Mutex<()>>,
    process_exit: Arc<AtomicU8>,
    cancel_epoch: Arc<AtomicU64>,
    locks_waiting: Arc<AtomicUsize>,
    account_recovery_cancel: Arc<AccountRecoveryCancel>,
}

#[derive(Default)]
struct AccountRecoveryCancel {
    epoch: AtomicU64,
    woken: tokio::sync::Notify,
}

impl std::fmt::Debug for UnlockOrchestrator {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter
            .debug_struct("UnlockOrchestrator")
            .field("platform_unlock_key", &self.key.is_some())
            .finish()
    }
}

pub struct PlatformUnlockLockCancellation(Arc<AtomicUsize>);

impl Drop for PlatformUnlockLockCancellation {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl UnlockOrchestrator {
    pub fn new(key: Option<Arc<dyn PlatformUnlockKey>>) -> Self {
        Self {
            key,
            ..Self::default()
        }
    }

    pub(crate) fn with_unopenable_local_vault(
        self,
        vault: Option<crate::UnopenableLocalVault>,
    ) -> Self {
        Self {
            unopenable_local_vault: vault,
            ..self
        }
    }

    pub(crate) fn unopenable_local_vault(&self) -> Option<&crate::UnopenableLocalVault> {
        self.unopenable_local_vault.as_ref()
    }

    pub fn cancel_account_recovery(&self) {
        self.account_recovery_cancel
            .epoch
            .fetch_add(1, Ordering::SeqCst);
        self.account_recovery_cancel.woken.notify_waiters();
    }

    pub(crate) fn account_recovery_epoch(&self) -> u64 {
        self.account_recovery_cancel.epoch.load(Ordering::SeqCst)
    }

    pub(crate) async fn unless_account_recovery_cancelled<T>(
        &self,
        since: u64,
        work: impl std::future::Future<Output = T>,
    ) -> Option<T> {
        let woken = self.account_recovery_cancel.woken.notified();
        tokio::pin!(woken);
        woken.as_mut().enable();
        if self.account_recovery_epoch() != since {
            return None;
        }
        tokio::select! {
            output = work => Some(output),
            _ = woken => None,
        }
    }

    pub fn has_platform_unlock_key(&self) -> bool {
        self.key.is_some()
    }

    pub fn transition_gate(&self) -> &tokio::sync::Mutex<()> {
        &self.transition_gate
    }

    pub fn lock_cancellation(&self) -> PlatformUnlockLockCancellation {
        self.locks_waiting.fetch_add(1, Ordering::SeqCst);
        let cancel_before = self.cancel_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(key) = &self.key {
            key.cancel_before(cancel_before);
        }
        PlatformUnlockLockCancellation(Arc::clone(&self.locks_waiting))
    }

    pub fn platform_unlock_ceremony(
        &self,
        runtime: &FacetsRuntime,
    ) -> Result<PlatformUnlockCeremony, &'static str> {
        let diagnostics = runtime.runtime_diagnostics_recorder();
        let record = |class: Class| {
            diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                RuntimeDiagnosticStage::ACCOUNT_AUTH,
                class,
                false,
            )
        };
        let Some(key) = self.key.clone() else {
            record(Class::NATIVE_UNLOCK_PORT_NOT_CONFIGURED);
            return Err("platform-unlock-unavailable");
        };
        let cancel_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        if self.locks_waiting.load(Ordering::SeqCst) > 0 {
            record(Class::NATIVE_UNLOCK_LOCK_IN_PROGRESS);
            return Err(LOCK_CANCELLED_REASON);
        }
        Ok(PlatformUnlockCeremony {
            key,
            cancel_epoch,
            diagnostics,
        })
    }

    async fn spawn_unlock_ceremony<Request: Send + 'static>(
        &self,
        host: &impl CommandHost,
        request: Request,
        failure_site: facets_runtime::TaskFailureSite,
        run: impl FnOnce(&PlatformUnlockCeremony, &Request) -> PlatformUnlockOutcomeBytes
            + Send
            + 'static,
    ) -> Result<(Request, Zeroizing<Vec<u8>>), &'static str> {
        let ceremony = self.platform_unlock_ceremony(host.runtime())?;
        host.run_blocking("native-account-ceremony", failure_site, move |_host| {
            run(&ceremony, &request)
                .map(|response| (request, response))
                .map_err(CeremonyRefusal)
        })
        .await
        .unwrap_or(Err(CeremonyRefusal("platform-unlock-unavailable")))
        .map_err(|refusal| refusal.0)
    }

    pub async fn spawn_unlock_key_unwrap(
        &self,
        host: &impl CommandHost,
        request: RuntimePlatformUnlockUnwrapRequest,
    ) -> Result<(RuntimePlatformUnlockUnwrapRequest, Zeroizing<Vec<u8>>), &'static str> {
        let diagnostics = host.runtime().runtime_diagnostics_recorder();
        self.spawn_unlock_ceremony(
            host,
            request,
            facets_runtime::TaskFailureSite::NativeUnlockUnwrapTask,
            move |ceremony, request| {
                ceremony.unwrap_with_platform_unlock_key(request, &diagnostics)
            },
        )
        .await
    }

    pub async fn spawn_unlock_key_challenge(
        &self,
        host: &impl CommandHost,
        request: RuntimePlatformUnlockProofRequest,
    ) -> Result<(RuntimePlatformUnlockProofRequest, Zeroizing<Vec<u8>>), &'static str> {
        self.spawn_unlock_ceremony(
            host,
            request,
            facets_runtime::TaskFailureSite::NativeUnlockChallengeTask,
            |ceremony, request| ceremony.sign_platform_unlock_challenge(request),
        )
        .await
    }

    pub async fn spawn_unlock_key_creation(
        &self,
        host: &impl CommandHost,
        request: RuntimePlatformUnlockKeyCreateRequest,
    ) -> Result<(RuntimePlatformUnlockKeyCreateRequest, Zeroizing<Vec<u8>>), &'static str> {
        self.spawn_unlock_ceremony(
            host,
            request,
            facets_runtime::TaskFailureSite::NativeUnlockCreationTask,
            |ceremony, request| ceremony.create_platform_unlock_key(request),
        )
        .await
    }

    pub async fn capture_fresh_proof(
        &self,
        host: &impl CommandHost,
        purpose: RuntimePlatformUnlockPurpose,
    ) -> Result<(RuntimePlatformUnlockProofRequest, Zeroizing<Vec<u8>>), &'static str> {
        let request = host
            .runtime()
            .account()
            .platform_unlock_proof_request(purpose)
            .map_err(command_report_reason)?;
        self.spawn_unlock_key_challenge(host, request).await
    }

    pub fn process_exit_state(&self) -> Arc<AtomicU8> {
        Arc::clone(&self.process_exit)
    }

    pub fn begin_process_exit(&self) -> bool {
        self.process_exit
            .compare_exchange(
                NO_PROCESS_EXIT,
                QUIT_PROCESS_EXIT,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub fn begin_session_ending_process_exit(&self) {
        self.process_exit
            .store(SESSION_ENDING_PROCESS_EXIT, Ordering::Release);
    }

    pub fn finish_cancelled_process_exit(&self, restore_exit_state: impl FnOnce()) -> bool {
        if self.process_exit.load(Ordering::Acquire) == SESSION_ENDING_PROCESS_EXIT {
            return false;
        }
        restore_exit_state();
        self.process_exit
            .compare_exchange(
                QUIT_PROCESS_EXIT,
                NO_PROCESS_EXIT,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub fn ensure_process_exit_not_pending(&self) -> Result<(), Class> {
        if self.process_exit.load(Ordering::Acquire) == NO_PROCESS_EXIT {
            Ok(())
        } else {
            Err(Class::PROCESS_EXIT_PENDING)
        }
    }

    pub async fn prepare_for_process_exit_after_ceremony(
        &self,
        runtime: &FacetsRuntime,
    ) -> facets_runtime::RuntimeCommandReport {
        let _platform_unlock_cancellation = self.lock_cancellation();
        let _transition_guard = self.transition_gate.lock().await;
        runtime.prepare_for_process_exit()
    }

    pub fn lock_presentation(
        &self,
        runtime: &FacetsRuntime,
    ) -> facets_runtime::RuntimeCommandReport {
        let _platform_unlock_cancellation = self.lock_cancellation();
        runtime.authority().lock_presentation()
    }

    pub async fn close_data(
        &self,
        runtime: &FacetsRuntime,
    ) -> facets_runtime::RuntimeCommandReport {
        let _platform_unlock_cancellation = self.lock_cancellation();
        let _transition_guard = self.transition_gate.lock().await;
        runtime.vault_lock()
    }

    pub async fn unlock(&self, host: &impl CommandHost) -> BackendCommandDto {
        let runtime = host.runtime();
        let command = self.run_unlock_command(host, "vault-unlock").await;
        if command.status == facets_ipc::BackendCommandStatusDto::Applied {
            let _ = runtime
                .account()
                .mark_remote_authority_verified_from_bootstrap_record();
        }
        command
    }

    async fn run_unlock_command(
        &self,
        host: &impl CommandHost,
        command: &'static str,
    ) -> BackendCommandDto {
        let runtime = host.runtime();
        let _transition_guard = self.transition_gate.lock().await;
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return unavailable_command(command, runtime, reason);
        }
        if runtime.authority().presentation_locked() {
            let (_, _, locked_generation) = runtime.authority().presented_authority_snapshot();
            let (request, response) = match self
                .capture_fresh_proof(host, RuntimePlatformUnlockPurpose::PresentationUnlock)
                .await
            {
                Ok(proof) => proof,
                Err(reason) => return unavailable_command(command, runtime, reason),
            };
            let report = match run_runtime(host, move |runtime| {
                runtime.unlock_presentation_with_platform_unlock_response(
                    request,
                    &response,
                    locked_generation,
                )
            })
            .await
            {
                Ok(report) => report,
                Err(reason) => return unavailable_command(command, runtime, reason),
            };
            return command_from_report(command, runtime, report);
        }
        let initial_report = match run_runtime(host, FacetsRuntime::vault_unlock).await {
            Ok(report) => report,
            Err(reason) => return unavailable_command(command, runtime, reason),
        };
        let initial = command_from_report(command, runtime, initial_report);
        if initial.unavailable_reason.as_deref() != Some("platform-unlock-required") {
            return initial;
        }
        let request = match runtime.account().platform_unlock_unwrap_request() {
            Ok(request) => request,
            Err(report) => return command_from_report(command, runtime, report),
        };
        let (request, response) = match self.spawn_unlock_key_unwrap(host, request).await {
            Ok(unwrapped) => unwrapped,
            Err(error) => return unavailable_command(command, runtime, error),
        };
        let retry_report = match run_runtime(host, move |runtime| {
            runtime
                .account()
                .vault_unlock_with_platform_unlock_response(&request, &response)
        })
        .await
        {
            Ok(report) => report,
            Err(reason) => return unavailable_command(command, runtime, reason),
        };
        command_from_report(command, runtime, retry_report)
    }

    pub async fn create_unlock_key(&self, host: &impl CommandHost) -> BackendCommandDto {
        const COMMAND: &str = "account-create-unlock-key";
        let runtime = host.runtime();
        let _transition_guard = self.transition_gate.lock().await;
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return unavailable_command(COMMAND, runtime, reason);
        }
        let initial_report = match run_runtime(host, |runtime| {
            runtime
                .account()
                .complete_local_account_unlock_key_binding()
        })
        .await
        {
            Ok(report) => report,
            Err(reason) => return unavailable_command(COMMAND, runtime, reason),
        };
        let initial = command_from_report(COMMAND, runtime, initial_report);
        if initial.unavailable_reason.as_deref() != Some("platform-unlock-key-required") {
            return initial;
        }
        let request = match runtime.account().platform_unlock_key_create_request() {
            Ok(request) => request,
            Err(report) => return command_from_report(COMMAND, runtime, report),
        };
        let (request, response) = match self.spawn_unlock_key_creation(host, request).await {
            Ok(created) => created,
            Err(error) => return unavailable_command(COMMAND, runtime, error),
        };
        let runtime_report = match run_runtime(host, move |runtime| {
            runtime
                .account()
                .complete_local_account_unlock_key_binding_from_response(&request, &response)
        })
        .await
        {
            Ok(report) => report,
            Err(reason) => return unavailable_command(COMMAND, runtime, reason),
        };
        command_from_report(COMMAND, runtime, runtime_report)
    }

    pub async fn confirm_manual_verification(
        &self,
        host: &impl CommandHost,
        runtime: &FacetsRuntime,
        request_dto: facets_ipc::ConfirmManualVerificationRequestDto,
    ) -> facets_ipc::ConfirmManualVerificationResponseDto {
        let _transition_guard = self.transition_gate().lock().await;
        if let Some(reason) = runtime.authority().startup_unavailable_reason() {
            return manual_verification_response_from_command(unavailable_command(
                "confirm-manual-verification",
                runtime,
                reason,
            ));
        }
        let challenge = match runtime
            .security_engine()
            .prepare_manual_verification_user_presence_challenge(&request_dto.session_id)
        {
            Ok(challenge) => challenge,
            Err(report) => {
                return manual_verification_response_from_command(command_from_report(
                    "confirm-manual-verification",
                    runtime,
                    report,
                ))
            }
        };
        let request = match runtime
            .account()
            .platform_unlock_proof_request(RuntimePlatformUnlockPurpose::ConfirmVerification)
        {
            Ok(request) => request,
            Err(report) => {
                return manual_verification_response_from_command(command_from_report(
                    "confirm-manual-verification",
                    runtime,
                    report,
                ))
            }
        };
        let (request, response) = match self.spawn_unlock_key_challenge(host, request).await {
            Ok(signed) => signed,
            Err(error) => {
                return manual_verification_response_from_command(unavailable_command(
                    "confirm-manual-verification",
                    runtime,
                    error,
                ))
            }
        };
        match runtime.confirm_manual_verification_with_platform_unlock_response(
            &challenge,
            request,
            &response,
            |runtime| facets_ipc::confirm_manual_verification(runtime, request_dto),
        ) {
            Ok(response) => response,
            Err(report) => manual_verification_response_from_command(command_from_report(
                "confirm-manual-verification",
                runtime,
                report,
            )),
        }
    }

    pub async fn delete_space(
        &self,
        host: impl CommandHost,
        request: facets_ipc::DeleteSpaceRequestDto,
        expected_authority_fingerprint: Option<String>,
    ) -> facets_ipc::SpaceMembershipMutationResultDto {
        if self.ensure_process_exit_not_pending().is_err()
            || host
                .runtime()
                .authority()
                .startup_unavailable_reason()
                .is_some()
        {
            return facets_ipc::unavailable_space_deletion_result(
                request.client_mutation_id,
                facets_ipc::SpaceRefusalReasonDto::Unavailable,
            );
        }
        let preparation_request = facets_runtime::DeleteSpaceRequest {
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        };
        let preparation_fingerprint = expected_authority_fingerprint.clone();
        let recorded_request = request.clone();
        let recorded_fingerprint = expected_authority_fingerprint.clone();
        let challenge = match facets_ipc::execute_membership_work(
            Arc::new(host.clone()),
            request.client_mutation_id.clone(),
            "spaces.delete-space",
            move |runtime| {
                facets_ipc::existing_delete_space_result(
                    runtime,
                    &recorded_request,
                    recorded_fingerprint.as_deref(),
                )
            },
            move |runtime| {
                runtime
                    .spaces()
                    .prepare_space_delete(&preparation_request, preparation_fingerprint.as_deref())
                    .map_err(|error| {
                        facets_ipc::delete_space_error_result(
                            runtime,
                            preparation_request.client_mutation_id.clone(),
                            &error,
                        )
                    })
            },
        )
        .await
        {
            Ok(challenge) => challenge,
            Err(response) => {
                facets_ipc::publish_membership_work(&host, &response);
                return response;
            }
        };
        if !self.has_platform_unlock_key() {
            return facets_ipc::unavailable_space_deletion_result(
                request.client_mutation_id,
                facets_ipc::SpaceRefusalReasonDto::Unavailable,
            );
        }
        let proof = {
            let _transition_guard = self.transition_gate().lock().await;
            let runtime = host.runtime();
            if let Some(response) = facets_ipc::existing_delete_space_result(
                runtime,
                &request,
                expected_authority_fingerprint.as_deref(),
            ) {
                facets_ipc::publish_membership_work(&host, &response);
                return response;
            }
            async {
                let (unlock_request, unlock_response) = self
                    .capture_fresh_proof(&host, RuntimePlatformUnlockPurpose::DeleteSpace)
                    .await?;
                self.ensure_process_exit_not_pending()
                    .map_err(facets_runtime::RuntimeDiagnosticErrorClass::as_str)?;
                runtime
                    .account()
                    .space_deletion_fresh_proof_from_platform_unlock_response(
                        challenge,
                        unlock_request,
                        &unlock_response,
                    )
                    .map_err(command_report_reason)
            }
            .await
        };
        let proof = match proof {
            Ok(proof) => Arc::new(proof),
            Err(reason) => {
                facets_ipc::MembershipMutationHost::record_membership_readiness_transition(
                    &host,
                    facets_runtime::RuntimeDiagnosticStage::GUARDED_MUTATION,
                    "fresh-proof-refused",
                    Some(reason),
                );
                return facets_ipc::unavailable_space_deletion_result(
                    request.client_mutation_id,
                    facets_ipc::SpaceRefusalReasonDto::FreshProofRequired,
                );
            }
        };
        let process_exit = self.clone();
        let recorded_request = request.clone();
        let recorded_fingerprint = expected_authority_fingerprint.clone();
        facets_ipc::execute_membership_mutation(
            host,
            request.client_mutation_id.clone(),
            "spaces.delete-space",
            move |runtime| {
                facets_ipc::existing_delete_space_result(
                    runtime,
                    &recorded_request,
                    recorded_fingerprint.as_deref(),
                )
            },
            move |runtime| {
                if process_exit.ensure_process_exit_not_pending().is_err() {
                    return facets_ipc::unavailable_space_deletion_result(
                        request.client_mutation_id,
                        facets_ipc::SpaceRefusalReasonDto::Unavailable,
                    );
                }
                facets_ipc::ipc_delete_space(
                    runtime,
                    request,
                    proof.as_ref(),
                    expected_authority_fingerprint.as_deref(),
                )
            },
        )
        .await
    }

    pub fn require_platform_unlock_key(&self, runtime: &FacetsRuntime) -> Result<(), &'static str> {
        self.platform_unlock_ceremony(runtime).map(|_ceremony| ())
    }

    pub async fn delete_account(
        &self,
        app: &impl CommandHost,
        request: facets_ipc::DeleteAccountRequestDto,
        expected_authority_fingerprint: Option<String>,
    ) -> facets_ipc::DeleteAccountResponseDto {
        if self.ensure_process_exit_not_pending().is_err() {
            return facets_ipc::delete_account_unavailable(
                &request,
                facets_ipc::SpaceRefusalReasonDto::Unavailable,
            );
        }
        let runtime = app.runtime();
        let proof = match request.confirm_with {
            None => Ok(None),
            Some(facets_ipc::AccountDeletionConfirmationDto::TouchId) => self
                .capture_account_deletion_unlock_key_proof(
                    app,
                    runtime,
                    &request.client_mutation_id,
                )
                .await
                .map(Some),
            Some(facets_ipc::AccountDeletionConfirmationDto::RecoveryPhrase) => {
                self.account_deletion_recovery_phrase_proof(app, &request.client_mutation_id)
                    .await
            }
        };
        let proof = match proof {
            Ok(proof) => proof,
            Err(reason) => {
                return facets_ipc::delete_account_unavailable(
                    &request,
                    account_deletion_proof_refusal(reason),
                )
            }
        };
        let dispatch_authority = match expected_authority_fingerprint {
            Some(expected) => match runtime
                .runtime_authority()
                .pin_local_bridge_dispatch_authority(&expected)
            {
                Ok(guard) => Some(guard),
                Err(report) => {
                    return facets_ipc::delete_account_unavailable(
                        &request,
                        account_deletion_dispatch_refusal(report),
                    )
                }
            },
            None => None,
        };
        let apply = || facets_ipc::ipc_delete_account(runtime, request, proof.as_ref());
        match dispatch_authority {
            Some(authority) => authority.with_current_authority(apply),
            None => apply(),
        }
    }

    async fn capture_account_deletion_unlock_key_proof(
        &self,
        app: &impl CommandHost,
        runtime: &FacetsRuntime,
        client_mutation_id: &str,
    ) -> Result<facets_runtime::RuntimeRecoveryPhraseFreshProof, &'static str> {
        self.require_platform_unlock_key(runtime)?;
        let _transition_guard = self.transition_gate().lock().await;
        let challenge = runtime
            .account()
            .prepare_account_delete_fresh_proof(client_mutation_id)
            .map_err(command_report_reason)?;
        let (unlock_request, unlock_response) = self
            .capture_fresh_proof(app, RuntimePlatformUnlockPurpose::DeleteAccount)
            .await?;
        self.ensure_process_exit_not_pending()
            .map_err(facets_runtime::RuntimeDiagnosticErrorClass::as_str)?;
        runtime
            .account()
            .account_deletion_fresh_proof_from_platform_unlock_response(
                challenge,
                unlock_request,
                &unlock_response,
            )
            .map_err(command_report_reason)
    }
}

pub fn command_report_reason(report: facets_runtime::RuntimeCommandReport) -> &'static str {
    report
        .reason
        .unwrap_or(Class::RECOVERY_PHRASE_UNAVAILABLE)
        .as_str()
}

pub async fn run_runtime<T: Send + 'static>(
    host: &impl CommandHost,
    action: impl FnOnce(&FacetsRuntime) -> T + Send + 'static,
) -> Result<T, &'static str> {
    host.run_blocking(
        "vault-crypto",
        facets_runtime::TaskFailureSite::VaultCryptoTask,
        move |host| action(host.runtime()),
    )
    .await
    .or(Err("vault-crypto-task-unavailable"))
}

fn manual_verification_response_from_command(
    command: BackendCommandDto,
) -> facets_ipc::ConfirmManualVerificationResponseDto {
    facets_ipc::ConfirmManualVerificationResponseDto {
        command,
        pin_entry_id: None,
        trust_source: None,
        user_presence_method_class: None,
    }
}

fn account_deletion_proof_refusal(_: &'static str) -> facets_ipc::SpaceRefusalReasonDto {
    facets_ipc::SpaceRefusalReasonDto::FreshProofRequired
}

fn account_deletion_dispatch_refusal(
    _: facets_runtime::RuntimeCommandReport,
) -> facets_ipc::SpaceRefusalReasonDto {
    facets_ipc::SpaceRefusalReasonDto::AuthorityTransitionInProgress
}

#[cfg(test)]
mod account_recovery_cancel_tests {
    use super::UnlockOrchestrator;

    #[tokio::test]
    async fn cancelling_ends_a_recovery_wait_that_would_never_finish() {
        let orchestrator = UnlockOrchestrator::default();
        let since = orchestrator.account_recovery_epoch();
        let waiting = orchestrator.clone();
        let wait = tokio::spawn(async move {
            waiting
                .unless_account_recovery_cancelled(since, std::future::pending::<()>())
                .await
        });
        tokio::task::yield_now().await;
        orchestrator.cancel_account_recovery();
        assert_eq!(wait.await.ok(), Some(None));
    }

    #[tokio::test]
    async fn an_earlier_cancel_does_not_end_the_next_attempt() {
        let orchestrator = UnlockOrchestrator::default();
        orchestrator.cancel_account_recovery();
        let since = orchestrator.account_recovery_epoch();
        assert_eq!(
            orchestrator
                .unless_account_recovery_cancelled(since, async { 7 })
                .await,
            Some(7)
        );
    }
}
