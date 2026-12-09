use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use facets_crypto::PushWakeSecret;
use facets_sync::relay::transport::push_wake::{
    ApnsEnvironment, PushRegistrationRemoveRequest, PushRegistrationRequest,
    PushSecretRetireRequest, PushWake, PushWakeKind, PushWakeRequest, PUSH_WAKE_MAX_ADDRESSES,
};

use crate::runtime_capabilities::RuntimeRelayAccess as _;
use crate::FacetsRuntime;

const ALERT_BURST_MS: u64 = 60_000;
const REGISTRATION_RENEWAL_MS: u64 = 7 * 24 * 60 * 60 * 1_000;

#[derive(Default)]
pub(crate) struct PushWakeFlush {
    running: AtomicBool,
    owed: AtomicBool,
    progress: std::sync::Mutex<PushWakeProgress>,
    owed_alone: std::sync::Mutex<Vec<PushWake>>,
}

const REGISTRATION_SLOT: crate::RuntimeBootstrapSecretSlot =
    crate::RuntimeBootstrapSecretSlot::PushRegistration;

#[derive(serde::Serialize, serde::Deserialize)]
struct KeptPushRegistration {
    owed_removal: bool,
    relay_confirmed_unix_ms: Option<u64>,
    environment: ApnsEnvironment,
    registration: PushRegistrationRemoveRequest,
}

#[derive(Default)]
struct PushWakeProgress {
    last_alert_unix_ms: HashMap<facets_sync::ScopeId, u64>,
}

impl PushWakeFlush {
    pub(crate) fn owe_alone(&self, wake: PushWake) {
        self.owed_alone
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(wake);
    }

    pub(crate) fn begin(&self) -> bool {
        self.owed.store(true, Ordering::Release);
        !self.running.swap(true, Ordering::AcqRel)
    }

    pub(crate) async fn run(&self, runtime: &FacetsRuntime) {
        loop {
            while self.owed.swap(false, Ordering::AcqRel) {
                runtime.flush_push_wakes(self).await;
            }
            self.running.store(false, Ordering::Release);
            if !self.owed.load(Ordering::Acquire) || self.running.swap(true, Ordering::AcqRel) {
                return;
            }
        }
    }
}

impl FacetsRuntime {
    fn held_device_list(&self) -> Option<facets_runtime_foundation::DeviceListContents> {
        let held = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .and_then(|mut store| {
                <facets_runtime_foundation::DeviceListContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)
            });
        match held {
            Ok(devices) => Some(devices),
            Err(error) => {
                self.record_push_wake_store_failure(&error);
                None
            }
        }
    }

    fn with_wake_secrets<T>(
        &self,
        read: impl FnOnce(
            &facets_runtime_foundation::DeviceListContents,
            &facets_crypto::LocalRootSecret,
        ) -> T,
    ) -> Option<T> {
        let devices = self.held_device_list()?;
        match self
            .account()
            .with_host_local_root(|root| read(&devices, root))
        {
            Ok(read) => Some(read),
            Err(unavailable) => {
                self.record_push_wake_failure(unavailable.reason.diagnostic_class());
                None
            }
        }
    }

    pub(crate) fn current_push_wake_secret(&self) -> Option<PushWakeSecret> {
        self.with_wake_secrets(|devices, root| devices.current_wake_secret(root).1)
    }

    fn record_push_wake_failure(&self, class: crate::RuntimeDiagnosticErrorClass) {
        self.diagnostics.record_runtime_local_failure(
            "push-wake",
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            class,
            true,
        );
    }

    fn record_push_relay_failure(&self, error: &facets_sync::RelayClientError) {
        self.record_runtime_relay_failure(
            "push-wake",
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            error,
        );
    }

    fn record_push_wake_store_failure(&self, error: &facets_store::StoreError) {
        self.record_push_wake_failure(
            crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                error,
            ),
        );
    }

    pub(crate) fn mark_mutation_alerts_members(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &str,
        only_accounts: &[String],
    ) {
        let marked = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .and_then(|mut store| {
                store.mark_opaque_update_alerts_members(
                    scope_id,
                    stream_id,
                    client_mutation_id,
                    only_accounts,
                )
            });
        if let Err(error) = marked {
            self.record_push_wake_store_failure(&error);
        }
    }

    async fn send_push_wakes(&self, wakes: Vec<PushWake>) -> bool {
        let Some(mut client) = self.sessionless_relay_client() else {
            return false;
        };
        for wakes in wakes.chunks(PUSH_WAKE_MAX_ADDRESSES) {
            let request = PushWakeRequest {
                wakes: wakes.to_vec(),
            };
            if let Err(error) = client.wake_push_async(&request).await {
                self.record_push_relay_failure(&error);
                return false;
            }
        }
        true
    }

    async fn send_owed_wakes_alone(&self, flush: &PushWakeFlush) {
        let owed = std::mem::take(
            &mut *flush
                .owed_alone
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        for wake in owed {
            if !self.send_push_wakes(vec![wake.clone()]).await {
                flush.owe_alone(wake);
            }
        }
    }

    async fn flush_push_wakes(&self, flush: &PushWakeFlush) {
        self.send_owed_wakes_alone(flush).await;
        let (Ok(binding), Some(now_unix_ms)) = (
            self.authority().required_account_binding(),
            facets_clock_entropy::positive_unix_time_ms(),
        ) else {
            return;
        };
        let last_alert_unix_ms = flush
            .progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .last_alert_unix_ms
            .clone();
        let owed = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .and_then(|mut store| store.owed_push_wakes(&binding.account_id));
        let owed = match owed {
            Ok(Some(owed)) => owed,
            Ok(None) => return,
            Err(error) => return self.record_push_wake_store_failure(&error),
        };
        let Some(own) = self.current_push_wake_secret() else {
            return;
        };
        let mut alerted = Vec::new();
        let mut members = BTreeMap::<String, PushWakeKind>::new();
        for space in &owed.spaces {
            let space_alert = space.alerts_whole_space
                && last_alert_unix_ms
                    .get(&space.scope_id)
                    .is_none_or(|last| now_unix_ms.saturating_sub(*last) >= ALERT_BURST_MS);
            if space_alert {
                alerted.push(space.scope_id.clone());
            }
            for member in &space.members {
                let kind = if space_alert || member.named {
                    PushWakeKind::Alert
                } else {
                    PushWakeKind::Silent
                };
                let held = members.entry(member.address.clone()).or_insert(kind);
                *held = (*held).max(kind);
            }
        }
        let members = members
            .into_iter()
            .map(|(address, kind)| PushWake { address, kind })
            .collect::<Vec<_>>();
        let own = vec![PushWake {
            address: own.address(),
            kind: PushWakeKind::Silent,
        }];
        if (members.is_empty() || self.send_push_wakes(members).await)
            && self.send_push_wakes(own).await
        {
            let cleared = self
                .store
                .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
                .and_then(|mut store| store.clear_owed_push_wakes(owed.through_owed_id));
            if let Err(error) = cleared {
                self.record_push_wake_store_failure(&error);
            }
            let mut progress = flush
                .progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for scope_id in alerted {
                progress.last_alert_unix_ms.insert(scope_id, now_unix_ms);
            }
        }
    }

    fn push_wake_secret_text(&self) -> Option<String> {
        self.current_push_wake_secret().as_ref().map(secret_text)
    }

    pub async fn register_push_token(
        &self,
        apns_token: String,
        environment: ApnsEnvironment,
    ) -> bool {
        if self
            .kept_push_registration()
            .is_some_and(|kept| kept.owed_removal)
            || !matches!(self.account().account_remote_authority_linked(), Ok(true))
            || self
                .cloud_session()
                .configured_cloud_relay_config_with_fence()
                .await
                .is_err()
        {
            return false;
        }
        let (Some(wake_secret), Some(mut client)) = (
            self.push_wake_secret_text(),
            self.sessionless_relay_client(),
        ) else {
            return false;
        };
        let registration = PushRegistrationRemoveRequest {
            wake_secret: wake_secret.clone(),
            apns_token: apns_token.clone(),
        };
        if !self.keep_push_registration(&KeptPushRegistration {
            owed_removal: false,
            relay_confirmed_unix_ms: None,
            environment,
            registration: registration.clone(),
        }) {
            return false;
        }
        let request = PushRegistrationRequest {
            wake_secret,
            apns_token,
            environment,
        };
        let sent = client
            .register_push_async(&request)
            .await
            .inspect_err(|error| self.record_push_relay_failure(error))
            .is_ok();
        if let Some(mut kept) = self
            .kept_push_registration()
            .filter(|kept| sent && kept.registration == registration)
        {
            kept.relay_confirmed_unix_ms = facets_clock_entropy::positive_unix_time_ms();
            self.keep_push_registration(&kept);
        }
        sent
    }

    pub(crate) fn owe_push_registration_removal(&self) {
        let Some(mut kept) = self.kept_push_registration() else {
            return;
        };
        kept.owed_removal = true;
        self.keep_push_registration(&kept);
    }

    pub async fn settle_push_registration(&self) {
        let opened = self.main_store_is_open();
        if opened {
            self.retire_replaced_wake_secrets().await;
        }
        let Some(kept) = self.kept_push_registration() else {
            return;
        };
        if !kept.owed_removal {
            let confirmed_lately = kept
                .relay_confirmed_unix_ms
                .zip(facets_clock_entropy::positive_unix_time_ms())
                .and_then(|(confirmed, now)| now.checked_sub(confirmed))
                .is_some_and(|age| age < REGISTRATION_RENEWAL_MS);
            if opened
                && self.push_wake_secret_text().is_some_and(|current| {
                    !confirmed_lately || current != kept.registration.wake_secret
                })
            {
                self.register_push_token(kept.registration.apns_token, kept.environment)
                    .await;
            }
            return;
        }
        let Some(mut client) = self.sessionless_relay_client() else {
            return;
        };
        match client
            .remove_push_registration_async(&kept.registration)
            .await
        {
            Ok(()) => self.forget_push_registration(),
            Err(error) => self.record_push_relay_failure(&error),
        }
    }

    async fn retire_replaced_wake_secrets(&self) {
        const RETIRE: facets_store::SyncStepKind = facets_store::SyncStepKind::WakeSecretRetire;
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return;
        };
        let owed = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .and_then(|mut store| {
                let mut due = Vec::new();
                for address in store.list_sync_step_retry_keys(RETIRE)? {
                    if !store.sync_step_retry_waiting(RETIRE, &address, now_unix_ms)? {
                        due.push(address);
                    }
                }
                Ok(due)
            });
        let owed = match owed {
            Ok(owed) if !owed.is_empty() => owed,
            Ok(_) => return,
            Err(error) => return self.record_push_wake_store_failure(&error),
        };
        let (Some(secrets), Some(mut client)) = (
            self.with_wake_secrets(|devices, root| {
                owed.iter()
                    .map(|address| devices.wake_secret_at(address, root))
                    .collect::<Vec<_>>()
            }),
            self.sessionless_relay_client(),
        ) else {
            return;
        };
        for (address, secret) in owed.into_iter().zip(secrets) {
            let failed = match secret {
                Some(secret) => {
                    let wake = PushWake {
                        address: address.clone(),
                        kind: PushWakeKind::Silent,
                    };
                    let request = PushSecretRetireRequest {
                        wake_secret: secret_text(&secret),
                    };
                    !self.send_push_wakes(vec![wake]).await
                        || client
                            .retire_push_secret_async(&request)
                            .await
                            .inspect_err(|error| self.record_push_relay_failure(error))
                            .is_err()
                }
                None => false,
            };
            let recorded = self
                .store
                .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
                .and_then(|mut store| {
                    let Some(retry) = store.load_sync_step_retry(RETIRE, &address)? else {
                        return Ok(());
                    };
                    if failed {
                        let attempts = retry.attempt_count.saturating_add(1);
                        store.save_sync_step_retry(
                            RETIRE,
                            &address,
                            attempts,
                            facets_sync::delivery_next_retry_unix_ms(now_unix_ms, attempts),
                        )
                    } else {
                        store
                            .settle_owed_sync_step(RETIRE, &address, retry.owed_mark, None)
                            .map(drop)
                    }
                });
            if let Err(error) = recorded {
                self.record_push_wake_store_failure(&error);
            }
            if failed {
                return;
            }
        }
    }

    fn push_registration_keychain(
        &self,
    ) -> Option<std::sync::Arc<dyn crate::RuntimeBootstrapSecretPort + Send + Sync>> {
        self.authority
            .keeps_background_work_behind_presentation_lock()
            .then(|| self.device_secret_port.clone())
            .flatten()
    }

    fn kept_push_registration(&self) -> Option<KeptPushRegistration> {
        let bytes = match self.push_registration_keychain()?.load(REGISTRATION_SLOT) {
            Ok(bytes) => bytes?,
            Err(failure) => {
                self.record_push_wake_failure(failure.diagnostic);
                return None;
            }
        };
        match serde_json::from_slice(&bytes) {
            Ok(kept) => Some(kept),
            Err(undecodable) => {
                drop(undecodable);
                self.record_push_wake_failure(
                    crate::RuntimeDiagnosticErrorClass::PUSH_REGISTRATION_DECODE,
                );
                None
            }
        }
    }

    fn keep_push_registration(&self, kept: &KeptPushRegistration) -> bool {
        let Some(keychain) = self.push_registration_keychain() else {
            return true;
        };
        let Ok(bytes) = serde_json::to_vec(kept) else {
            return false;
        };
        keychain
            .delete(REGISTRATION_SLOT)
            .and_then(|()| {
                keychain.add_if_absent(REGISTRATION_SLOT, facets_crypto::Zeroizing::new(bytes))
            })
            .inspect_err(|failure| self.record_push_wake_failure(failure.diagnostic))
            .is_ok()
    }

    fn forget_push_registration(&self) {
        let forgotten = self
            .push_registration_keychain()
            .map_or(Ok(()), |keychain| keychain.delete(REGISTRATION_SLOT));
        if let Err(failure) = forgotten {
            self.record_push_wake_failure(failure.diagnostic);
        }
    }

    fn sessionless_relay_client(&self) -> Option<facets_sync::HttpRelayClient> {
        let client = self
            .configured_sessionless_relay_config()
            .and_then(|config| {
                config
                    .map(|config| self.sync.configured_relay_http_client(config))
                    .transpose()
            });
        match client {
            Ok(client) => client,
            Err(error) => {
                self.record_push_relay_failure(&error);
                None
            }
        }
    }
}

fn secret_text(secret: &PushWakeSecret) -> String {
    base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        secret.bytes(),
    )
}
