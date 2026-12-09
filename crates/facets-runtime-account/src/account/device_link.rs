use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::{
    DeviceLinkAccount, DeviceLinkClerkKey, DeviceLinkCode, DeviceLinkCountersignature,
    DeviceLinkError, DeviceLinkGrant, DeviceLinkKeys, DeviceLinkPayload,
    DEVICE_LINK_CLERK_KEYS_MAX, RECOVERY_PHRASE_PUBLIC_KEY_BYTES,
};
use facets_runtime_foundation::runtime_foundation::command_status::LocalRuntimeState;
use facets_runtime_foundation::runtime_foundation::local_authority_contracts::{
    HostLocalRootReason, HostLocalRootUnavailable,
};
use facets_runtime_foundation::AccountSealedRecordPublicationError;
use facets_sync::relay::transport::device_link::{
    DeviceLinkRedeemRequest, DeviceLinkSlot, DEVICE_LINK_MESSAGE_TTL_SECONDS,
};
use facets_sync::{HttpRelayClient, RelayErrorCode};

use crate::RuntimeAccountRecoveryFailure;

const DEVICE_LINK_WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(750);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeDeviceLinkFailure {
    DeviceLimitReached,
    CodeInvalid,
    CodeExpired,
    CodeUsed,
    Cancelled,
    OtherAccount,
    MessageRefused,
    LocalUnlockRequired,
    Offline,
    NotOneOfYourDevices,
    ThisDevice,
    RemovalPending,
    Unavailable(crate::RuntimeDiagnosticErrorClass),
}

impl RuntimeDeviceLinkFailure {
    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::DeviceLimitReached => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_LIMIT_REACHED
            }
            Self::CodeInvalid => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CODE_INVALID,
            Self::CodeExpired => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CODE_EXPIRED,
            Self::CodeUsed => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CODE_USED,
            Self::Cancelled => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CANCELLED,
            Self::OtherAccount => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_OTHER_ACCOUNT,
            Self::MessageRefused => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_MESSAGE_REFUSED,
            Self::LocalUnlockRequired => crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            Self::Offline => crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_OFFLINE,
            Self::NotOneOfYourDevices => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_NOT_ONE_OF_YOURS
            }
            Self::ThisDevice => crate::RuntimeDiagnosticErrorClass::DEVICE_REMOVAL_THIS_DEVICE,
            Self::RemovalPending => crate::RuntimeDiagnosticErrorClass::DEVICE_REMOVAL_PENDING,
            Self::Unavailable(class) => class,
        }
    }

    pub fn reason(self) -> &'static str {
        self.diagnostic_class().as_str()
    }

    pub fn from_reason(reason: &str) -> Option<Self> {
        [
            Self::DeviceLimitReached,
            Self::CodeInvalid,
            Self::CodeExpired,
            Self::CodeUsed,
            Self::Cancelled,
            Self::OtherAccount,
            Self::MessageRefused,
            Self::LocalUnlockRequired,
            Self::Offline,
            Self::NotOneOfYourDevices,
            Self::ThisDevice,
            Self::RemovalPending,
        ]
        .into_iter()
        .find(|failure| failure.reason() == reason)
    }

    fn from_relay(
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        error: &facets_sync::RelayClientError,
    ) -> Self {
        match error.relay_error().map(|response| response.code) {
            Some(RelayErrorCode::VerificationRequired) => Self::OtherAccount,
            _ if error.is_retryable() => Self::Offline,
            _ => {
                let class =
                    crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class());
                diagnostics.record_runtime_local_failure(
                    "device-link",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::diagnostics::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    error.is_retryable(),
                );
                Self::Unavailable(class)
            }
        }
    }

    fn from_cloud_relay_config(
        error: facets_runtime_foundation::RuntimeCloudRelayConfigError,
    ) -> Self {
        match error {
            facets_runtime_foundation::RuntimeCloudRelayConfigError::CloudSession(session)
                if matches!(
                    crate::SyncGateRefusal::from(session),
                    crate::SyncGateRefusal::CloudSessionUnavailable
                ) =>
            {
                Self::Offline
            }
            error => Self::Unavailable(error.diagnostic_class()),
        }
    }

    fn from_recovery(failure: RuntimeAccountRecoveryFailure) -> Self {
        Self::Unavailable(failure.diagnostic_class())
    }

    fn from_link(error: DeviceLinkError, refused: Self) -> Self {
        match error {
            DeviceLinkError::Malformed | DeviceLinkError::OpenRefused => refused,
            DeviceLinkError::EntropyUnavailable => Self::Unavailable(
                crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_ENTROPY_UNAVAILABLE,
            ),
        }
    }

    fn from_local_root(error: HostLocalRootUnavailable) -> Self {
        match error.reason {
            HostLocalRootReason::LocalUnlockRequired => Self::LocalUnlockRequired,
            HostLocalRootReason::HostMaterialUnavailable => {
                Self::Unavailable(error.reason.diagnostic_class())
            }
        }
    }

    fn from_store(
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        error: &facets_store::StoreError,
    ) -> Self {
        diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error);
        Self::Unavailable(
            crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                error,
            ),
        )
    }

    fn from_device_list(
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        error: AccountSealedRecordPublicationError,
    ) -> Self {
        match error {
            AccountSealedRecordPublicationError::Store(error) => {
                diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    &error,
                );
                Self::Unavailable(error.diagnostic_class())
            }
            AccountSealedRecordPublicationError::Relay(error) => {
                Self::from_relay(diagnostics, &error)
            }
            AccountSealedRecordPublicationError::ContentsUnreadable => Self::Unavailable(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_CONTENTS_UNREADABLE,
            ),
            AccountSealedRecordPublicationError::LocalRootUnavailable => Self::LocalUnlockRequired,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDeviceLinkCode {
    pub text: String,
    pub expires_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuntimeDeviceLinkProgress {
    Waiting,
    Done,
}

struct ShowingLink {
    keys: DeviceLinkKeys,
    expires_at_unix_ms: u64,
    to_new_device: Option<DeviceLinkCode>,
    sealed_payload: Option<Vec<u8>>,
}

struct AnsweringLink {
    keys: DeviceLinkKeys,
    sealed_reply: Vec<u8>,
    expires_at_unix_ms: u64,
    payload: Option<DeviceLinkPayload>,
}

#[derive(Default)]
pub struct DeviceLinkSessions {
    showing: std::sync::Mutex<Option<ShowingLink>>,
    answering: std::sync::Mutex<Option<AnsweringLink>>,
    linked_countersignature: std::sync::Mutex<Option<DeviceLinkCountersignature>>,
}

const CLOCK_UNAVAILABLE: RuntimeDeviceLinkFailure = RuntimeDeviceLinkFailure::Unavailable(
    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
);

fn poisoned<T>(error: std::sync::PoisonError<T>) -> RuntimeDeviceLinkFailure {
    drop(error.into_inner());
    RuntimeDeviceLinkFailure::Unavailable(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE)
}

fn code_lifetime_ms() -> u64 {
    u64::try_from(DEVICE_LINK_MESSAGE_TTL_SECONDS).unwrap_or(600) * 1_000
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn begin_adding_device(&self) -> Result<RuntimeDeviceLinkCode, RuntimeDeviceLinkFailure> {
        self.refuse_past_the_device_limit()?;
        let keys = DeviceLinkKeys::generate().map_err(|error| {
            RuntimeDeviceLinkFailure::from_link(error, RuntimeDeviceLinkFailure::CodeInvalid)
        })?;
        let expires_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(CLOCK_UNAVAILABLE)?
            .saturating_add(code_lifetime_ms());
        let text = keys.code().to_text().to_string();
        *self.device_link_sessions.showing.lock().map_err(poisoned)? = Some(ShowingLink {
            keys,
            expires_at_unix_ms,
            to_new_device: None,
            sealed_payload: None,
        });
        Ok(RuntimeDeviceLinkCode {
            text,
            expires_at_unix_ms,
        })
    }

    pub fn cancel_adding_device(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        *self.device_link_sessions.showing.lock().map_err(poisoned)? = None;
        Ok(())
    }

    fn unexpired_showing<T>(
        &self,
        read: impl FnOnce(&mut ShowingLink) -> T,
    ) -> Result<T, RuntimeDeviceLinkFailure> {
        let mut showing = self.device_link_sessions.showing.lock().map_err(poisoned)?;
        let link = showing
            .as_mut()
            .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
        if facets_clock_entropy::positive_unix_time_ms().ok_or(CLOCK_UNAVAILABLE)?
            >= link.expires_at_unix_ms
        {
            *showing = None;
            return Err(RuntimeDeviceLinkFailure::CodeExpired);
        }
        Ok(read(link))
    }

    pub async fn wait_for_device_link_reply(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        loop {
            match self.take_device_link_reply_once().await {
                Ok(RuntimeDeviceLinkProgress::Done) => return Ok(()),
                Ok(RuntimeDeviceLinkProgress::Waiting) | Err(RuntimeDeviceLinkFailure::Offline) => {
                    facets_clock_entropy::sleep(DEVICE_LINK_WAIT_STEP).await
                }
                Err(failure) => return Err(failure),
            }
        }
    }

    async fn take_device_link_reply_once(
        &self,
    ) -> Result<RuntimeDeviceLinkProgress, RuntimeDeviceLinkFailure> {
        let mailbox_address = self.unexpired_showing(|link| link.keys.code().mailbox_address())?;
        let (client, _) = self.signed_in_relay().await?;
        let Some(reply) = client
            .take_device_link_message_async(DeviceLinkSlot::Reply, &mailbox_address)
            .await
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))?
        else {
            return Ok(RuntimeDeviceLinkProgress::Waiting);
        };
        self.unexpired_showing(|link| {
            link.to_new_device = Some(link.keys.open_reply(&reply).map_err(|error| {
                RuntimeDeviceLinkFailure::from_link(error, RuntimeDeviceLinkFailure::MessageRefused)
            })?);
            Ok(RuntimeDeviceLinkProgress::Done)
        })?
    }

    pub async fn send_device_link_payload(
        &self,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
    ) -> Result<(), RuntimeDeviceLinkFailure> {
        self.verify_platform_unlock_proof(
            request,
            response,
            crate::RuntimePlatformUnlockPurpose::AddDevice,
        )
        .map_err(|report| {
            RuntimeDeviceLinkFailure::Unavailable(
                report
                    .reason
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED),
            )
        })?;
        loop {
            match self.send_device_link_payload_once().await {
                Err(RuntimeDeviceLinkFailure::Offline) => {
                    facets_clock_entropy::sleep(DEVICE_LINK_WAIT_STEP).await
                }
                sent => return sent,
            }
        }
    }

    async fn signed_in_relay(
        &self,
    ) -> Result<
        (
            HttpRelayClient,
            facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionRequestFence,
        ),
        RuntimeDeviceLinkFailure,
    > {
        let configured = self
            .host
            .configured_cloud_relay_config_with_fence()
            .await
            .map_err(RuntimeDeviceLinkFailure::from_cloud_relay_config)?;
        let client = self
            .host
            .configured_relay_http_client(configured.relay_config)
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))?;
        Ok((client, configured.cloud_session_fence))
    }

    async fn send_device_link_payload_once(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        let (mailbox_address, sealed) = self.unexpired_showing(|link| {
            (
                link.keys.code().mailbox_address(),
                link.sealed_payload.clone(),
            )
        })?;
        let (client, fence) = self.signed_in_relay().await?;
        let relay_failure = |error: facets_sync::RelayClientError| {
            RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error)
        };
        let sealed = match sealed {
            Some(sealed) => sealed,
            None => {
                self.refuse_past_the_device_limit()?;
                let account = self.device_link_account()?;
                let refused = |error| {
                    RuntimeDeviceLinkFailure::from_link(
                        error,
                        RuntimeDeviceLinkFailure::MessageRefused,
                    )
                };
                let grant = DeviceLinkGrant::generate().map_err(refused)?;
                client
                    .issue_device_link_grant_async(&grant.sha256())
                    .await
                    .map_err(relay_failure)?;
                let to_new_device = self
                    .unexpired_showing(|link| link.to_new_device.take())?
                    .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
                let sealed = self
                    .with_host_local_root(|root| to_new_device.seal_payload(root, &account, &grant))
                    .map_err(RuntimeDeviceLinkFailure::from_local_root)?
                    .map_err(refused)?;
                self.unexpired_showing(|link| link.sealed_payload = Some(sealed.clone()))?;
                sealed
            }
        };
        client
            .put_device_link_message_async(DeviceLinkSlot::Payload, &mailbox_address, &sealed)
            .await
            .map_err(relay_failure)?;
        self.host
            .ensure_cloud_session_request_fence_current(&fence)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CLOUD_SESSION_STALE,
                    crate::RuntimeDiagnosticErrorClass::files_cloud_session_fence_diagnostic_class(
                        error,
                    ),
                    false,
                );
                RuntimeDeviceLinkFailure::Unavailable(
                    crate::RuntimeDiagnosticErrorClass::DEVICE_LINK_CLOUD_SESSION_STALE,
                )
            })?;
        self.cancel_adding_device()
    }

    fn refuse_past_the_device_limit(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        if matches!(
            self.authority.state(),
            LocalRuntimeState::Locked | LocalRuntimeState::Error
        ) {
            return Err(RuntimeDeviceLinkFailure::LocalUnlockRequired);
        }
        let (_, devices) = self
            .account_device_list()
            .map_err(|error| RuntimeDeviceLinkFailure::from_device_list(self.diagnostics, error))?;
        let allowance = self.account_billing_allowance().map_err(|error| {
            RuntimeDeviceLinkFailure::from_device_list(
                self.diagnostics,
                AccountSealedRecordPublicationError::Store(error),
            )
        })?;
        let active = u64::try_from(devices.active_devices().count()).unwrap_or(u64::MAX);
        if active.max(1) >= allowance.devices_allowed {
            return Err(RuntimeDeviceLinkFailure::DeviceLimitReached);
        }
        Ok(())
    }

    fn device_link_account(&self) -> Result<DeviceLinkAccount, RuntimeDeviceLinkFailure> {
        let binding = self.authority.required_account_binding().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
                error.diagnostic_class(),
                false,
            );
            RuntimeDeviceLinkFailure::LocalUnlockRequired
        })?;
        let unavailable = |error: facets_store::StoreError| {
            RuntimeDeviceLinkFailure::from_store(self.diagnostics, &error)
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(unavailable)?;
        let account_authority_generation = store
            .load_account_authority_generation(&binding.account_id)
            .map_err(unavailable)?;
        let mut phrase_public_key = [0_u8; RECOVERY_PHRASE_PUBLIC_KEY_BYTES];
        match store
            .load_recovery_phrase_public_key(&binding.account_id)
            .map_err(unavailable)?
        {
            Some(key) if key.len() == RECOVERY_PHRASE_PUBLIC_KEY_BYTES => {
                phrase_public_key.copy_from_slice(&key)
            }
            Some(_) | None => {
                return Err(RuntimeDeviceLinkFailure::Unavailable(
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNAVAILABLE,
                ))
            }
        }
        let clerk_key_history: Vec<DeviceLinkClerkKey> = store
            .load_directly_trusted_clerk_key_history(DEVICE_LINK_CLERK_KEYS_MAX)
            .map_err(unavailable)?
            .into_iter()
            .map(|entry| DeviceLinkClerkKey {
                entry_id: entry.entry_id,
                issuer_url: entry.issuer_url,
                jwks_snapshot_bytes: entry.jwks_snapshot_bytes,
                trusted_jwks_bytes: entry.directly_fetched_jwks_snapshot_bytes,
                captured_at_unix_ms: entry.captured_at_unix_ms,
            })
            .collect();
        let countersignature = store
            .load_identity_assertion_publication_state(&binding.account_id)
            .map_err(unavailable)?
            .and_then(|state| state.pending_countersignature)
            .filter(|pending| pending.authority_generation == account_authority_generation)
            .and_then(|pending| {
                Some(DeviceLinkCountersignature {
                    compact_jws_token: pending.compact_jws_token?,
                    link_challenge_id: pending.link_challenge_id,
                    clerk_subject_id: pending.clerk_subject_id,
                    authority_generation: pending.authority_generation,
                    issued_at_unix_ms: pending.issued_at_unix_ms,
                })
            });
        drop(store);
        let recovery_wrap =
            self.read_stable_bootstrap_manifest()
                .map_err(|error| RuntimeDeviceLinkFailure::Unavailable(error.diagnostic_class()))?
                .and_then(|manifest| {
                    manifest.wraps.into_iter().find(|wrap| {
                        wrap.provider_kind == facets_crypto::VaultProviderKind::Recovery
                    })
                })
                .and_then(|wrap| {
                    Some(facets_crypto::DeviceLinkRecoveryWrap {
                        wrap_id: wrap.wrap_id,
                        root_generation: wrap.root_generation,
                        wrapped_root: wrap.wrapped_root.expose_bytes().to_vec(),
                        recovery_root_binding_mac: wrap.recovery_root_binding_mac?,
                        public_metadata_json: wrap.public_metadata_json,
                    })
                })
                .ok_or(RuntimeDeviceLinkFailure::Unavailable(
                    RuntimeAccountRecoveryFailure::WrapMissing.diagnostic_class(),
                ))?;
        Ok(DeviceLinkAccount {
            facets_account_id: binding.account_id,
            vault_id: binding.vault_id,
            account_authority_generation,
            clerk_key_history,
            phrase_public_key,
            recovery_wrap,
            countersignature,
        })
    }

    pub async fn remove_device(&self, device_id: &str) -> Result<(), RuntimeDeviceLinkFailure> {
        if matches!(
            self.authority.state(),
            LocalRuntimeState::Locked | LocalRuntimeState::Error
        ) {
            return Err(RuntimeDeviceLinkFailure::LocalUnlockRequired);
        }
        let (binding, list) = self
            .account_device_list()
            .map_err(|error| RuntimeDeviceLinkFailure::from_device_list(self.diagnostics, error))?;
        if device_id == binding.device_id {
            return Err(RuntimeDeviceLinkFailure::ThisDevice);
        }
        if !list.device_is_active(device_id) {
            return Err(RuntimeDeviceLinkFailure::NotOneOfYourDevices);
        }
        let replaced_wake_address = self
            .with_host_local_root(|root| list.current_wake_secret(root).1.address())
            .map_err(RuntimeDeviceLinkFailure::from_local_root)?;
        let minted = facets_runtime_foundation::MintedWakeSecret::mint(
            facets_clock_entropy::positive_unix_time_ms().ok_or(CLOCK_UNAVAILABLE)?,
        );
        let removing = if list.device_is_handing_over(device_id) {
            list.with_removed(device_id)
        } else {
            list
        };
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                store.own_device_removal(
                    device_id,
                    &facets_runtime_foundation::AccountRecordContents::encoded_text(
                        &removing.with_minted_wake_secret(minted),
                    )?,
                    &replaced_wake_address,
                )
            })
            .map_err(|error| RuntimeDeviceLinkFailure::from_store(self.diagnostics, &error))?;
        let pending = |_| RuntimeDeviceLinkFailure::RemovalPending;
        let configured = self
            .host
            .configured_cloud_relay_config_with_fence()
            .await
            .map_err(pending)?;
        let mut client = self
            .host
            .configured_relay_http_client(configured.relay_config)
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))?;
        self.host
            .sign_out_removed_device(&mut client, device_id)
            .await
            .map_err(|error| {
                match RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error) {
                    RuntimeDeviceLinkFailure::Offline => RuntimeDeviceLinkFailure::RemovalPending,
                    failure => failure,
                }
            })?;
        self.record_device_signed_out(device_id)
            .map_err(|error| RuntimeDeviceLinkFailure::from_device_list(self.diagnostics, error))
    }

    pub async fn begin_linking_this_device(
        &self,
        code_text: &str,
    ) -> Result<(), RuntimeDeviceLinkFailure> {
        self.require_a_device_with_nothing_on_it()?;
        let code = DeviceLinkCode::from_text(code_text).map_err(|error| {
            RuntimeDeviceLinkFailure::from_link(error, RuntimeDeviceLinkFailure::CodeInvalid)
        })?;
        let reply = {
            let mut answering = self
                .device_link_sessions
                .answering
                .lock()
                .map_err(poisoned)?;
            match answering.as_ref() {
                Some(link) if link.keys.code().mailbox_address() == code.mailbox_address() => {
                    if facets_clock_entropy::positive_unix_time_ms().ok_or(CLOCK_UNAVAILABLE)?
                        >= link.expires_at_unix_ms
                    {
                        drop(answering);
                        self.cancel_linking_this_device()?;
                        return Err(RuntimeDeviceLinkFailure::CodeExpired);
                    }
                    link.sealed_reply.clone()
                }
                _ => {
                    let refused_code = |error| {
                        RuntimeDeviceLinkFailure::from_link(
                            error,
                            RuntimeDeviceLinkFailure::CodeInvalid,
                        )
                    };
                    let keys = DeviceLinkKeys::answering(&code).map_err(refused_code)?;
                    let sealed_reply = code.seal_reply(&keys).map_err(refused_code)?;
                    *answering = Some(AnsweringLink {
                        keys,
                        sealed_reply: sealed_reply.clone(),
                        expires_at_unix_ms: facets_clock_entropy::positive_unix_time_ms()
                            .ok_or(CLOCK_UNAVAILABLE)?
                            .saturating_add(code_lifetime_ms()),
                        payload: None,
                    });
                    sealed_reply
                }
            }
        };
        self.new_device_relay()?
            .put_device_link_message_async(DeviceLinkSlot::Reply, &code.mailbox_address(), &reply)
            .await
            .map_err(
                |error| match error.relay_error().map(|response| response.code) {
                    Some(RelayErrorCode::Conflict) => RuntimeDeviceLinkFailure::CodeUsed,
                    Some(RelayErrorCode::NotFound) => RuntimeDeviceLinkFailure::Offline,
                    _ => RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error),
                },
            )
    }

    pub async fn receive_device_link_payload(&self) -> Result<bool, RuntimeDeviceLinkFailure> {
        self.require_a_device_with_nothing_on_it()?;
        let (mailbox_address, expires_at_unix_ms) = {
            let answering = self
                .device_link_sessions
                .answering
                .lock()
                .map_err(poisoned)?;
            let answering = answering
                .as_ref()
                .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
            (
                answering.keys.code().mailbox_address(),
                answering.expires_at_unix_ms,
            )
        };
        if facets_clock_entropy::positive_unix_time_ms().ok_or(CLOCK_UNAVAILABLE)?
            >= expires_at_unix_ms
        {
            self.cancel_linking_this_device()?;
            return Err(RuntimeDeviceLinkFailure::CodeExpired);
        }
        let Some(sealed) = self
            .new_device_relay()?
            .take_device_link_message_async(DeviceLinkSlot::Payload, &mailbox_address)
            .await
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))?
        else {
            return Ok(false);
        };
        let payload = {
            let answering = self
                .device_link_sessions
                .answering
                .lock()
                .map_err(poisoned)?;
            answering
                .as_ref()
                .ok_or(RuntimeDeviceLinkFailure::Cancelled)?
                .keys
                .open_payload(&sealed)
                .map_err(|error| {
                    RuntimeDeviceLinkFailure::from_link(
                        error,
                        RuntimeDeviceLinkFailure::MessageRefused,
                    )
                })?
        };
        let wrap = &payload.account.recovery_wrap;
        self.prepare_account_recovery_wrap(
            facets_sync::relay::transport::account_recovery::AccountRecoveryWrapResponse {
                facets_account_id: payload.account.facets_account_id.clone(),
                vault_id: payload.account.vault_id.clone(),
                wrap_id: wrap.wrap_id.clone(),
                root_generation: wrap.root_generation,
                wrapped_root_base64: STANDARD.encode(&wrap.wrapped_root),
                recovery_root_binding_mac_base64: STANDARD.encode(&wrap.recovery_root_binding_mac),
                public_metadata_json: wrap.public_metadata_json.clone(),
                published_identity_assertion_base64: None,
            },
        )
        .map_err(RuntimeDeviceLinkFailure::from_recovery)?;
        let mut answering = self
            .device_link_sessions
            .answering
            .lock()
            .map_err(poisoned)?;
        answering
            .as_mut()
            .ok_or(RuntimeDeviceLinkFailure::Cancelled)?
            .payload = Some(payload);
        Ok(true)
    }

    pub async fn redeem_device_link_grant(
        &self,
        request: &crate::RuntimePlatformUnlockKeyCreateRequest,
    ) -> Result<(), RuntimeDeviceLinkFailure> {
        let device_id = request
            .recovery_routing()
            .map(|routing| routing.registration_device_binding_id())
            .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
        let redeem = {
            let answering = self
                .device_link_sessions
                .answering
                .lock()
                .map_err(poisoned)?;
            let answering = answering
                .as_ref()
                .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
            if facets_clock_entropy::positive_unix_time_ms().ok_or(CLOCK_UNAVAILABLE)?
                >= answering.expires_at_unix_ms
            {
                return Err(RuntimeDeviceLinkFailure::CodeExpired);
            }
            let payload = answering
                .payload
                .as_ref()
                .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
            DeviceLinkRedeemRequest {
                grant: payload.grant.to_text().to_string(),
                proof: super::link::signed_cloud_session_refresh_proof(
                    &payload.local_root,
                    &payload.account.facets_account_id,
                    device_id,
                    &STANDARD.encode(facets_crypto::account_binding_public_key_bytes(
                        &payload.local_root,
                    )),
                )
                .map_err(RuntimeDeviceLinkFailure::Unavailable)?,
            }
        };
        self.new_device_relay()?
            .redeem_device_link_grant_async(&redeem)
            .await
            .map_err(
                |error| match error.relay_error().map(|response| response.code) {
                    Some(RelayErrorCode::LinkExpired) => RuntimeDeviceLinkFailure::CodeExpired,
                    _ => RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error),
                },
            )
    }

    pub fn finish_linking_this_device(
        &self,
    ) -> Result<(), crate::runtime_foundation::command_status::RuntimeCommandReport> {
        self.mark_remote_authority_verified_from_bootstrap_record()?;
        let Some(countersignature) = self
            .device_link_sessions
            .linked_countersignature
            .lock()
            .map_err(|poisoned| {
                drop(poisoned.into_inner());
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE)
            })?
            .take()
        else {
            return Ok(());
        };
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| self.account_unavailable(error.diagnostic_class()))?;
        let kept: Result<(), crate::RuntimeStoreAccessError> = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(Into::into)
            .and_then(|mut store| {
                store.ensure_identity_assertion_publication_intent(
                    facets_store::NewIdentityAssertionPublicationIntent {
                        account_subject: binding.account_id.clone(),
                        device_id: binding.device_id.clone(),
                    },
                )?;
                Ok(store.record_pending_link_countersignature_request(
                    &binding.account_id,
                    &facets_store::PendingLinkCountersignature {
                        link_challenge_id: countersignature.link_challenge_id.clone(),
                        clerk_subject_id: countersignature.clerk_subject_id,
                        authority_generation: countersignature.authority_generation,
                        issued_at_unix_ms: countersignature.issued_at_unix_ms,
                        compact_jws_token: None,
                    },
                )?)
            });
        kept.map_err(|error| self.account_store_unavailable(error))?;
        self.record_link_minted_countersignature(
            &countersignature.link_challenge_id,
            &countersignature.compact_jws_token,
        )
        .map(drop)
    }

    pub fn cancel_linking_this_device(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        *self
            .device_link_sessions
            .answering
            .lock()
            .map_err(poisoned)? = None;
        self.discard_account_recovery_attempt()
            .map(|_| ())
            .map_err(RuntimeDeviceLinkFailure::from_recovery)
    }

    pub(crate) fn take_device_link_payload(
        &self,
    ) -> Result<DeviceLinkPayload, RuntimeDeviceLinkFailure> {
        let mut answering = self
            .device_link_sessions
            .answering
            .lock()
            .map_err(poisoned)?;
        let mut payload = answering
            .as_mut()
            .and_then(|answering| answering.payload.take())
            .ok_or(RuntimeDeviceLinkFailure::Cancelled)?;
        *answering = None;
        *self
            .device_link_sessions
            .linked_countersignature
            .lock()
            .map_err(poisoned)? = payload.account.countersignature.take();
        Ok(payload)
    }

    fn require_a_device_with_nothing_on_it(&self) -> Result<(), RuntimeDeviceLinkFailure> {
        if self.authority.state() != LocalRuntimeState::Locked
            || !matches!(
                self.query_locked_bootstrap_status().lifecycle,
                crate::RuntimeLockedBootstrapLifecycle::Uninitialized
                    | crate::RuntimeLockedBootstrapLifecycle::RecoveryPending
            )
        {
            return Err(RuntimeDeviceLinkFailure::Unavailable(
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
            ));
        }
        Ok(())
    }

    fn new_device_relay(&self) -> Result<HttpRelayClient, RuntimeDeviceLinkFailure> {
        let config = self
            .host
            .configured_account_recovery_relay_config()
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))?
            .ok_or(RuntimeDeviceLinkFailure::Unavailable(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PROVIDER_UNAVAILABLE,
            ))?;
        self.host
            .configured_relay_http_client(config)
            .map_err(|error| RuntimeDeviceLinkFailure::from_relay(self.diagnostics, &error))
    }
}
