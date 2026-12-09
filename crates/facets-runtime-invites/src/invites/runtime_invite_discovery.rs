use super::claim_processing::invite_relay_reason_from_cloud_config_error;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;

use facets_store::StoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredInviteDiscoveryReport {
    pub command: RuntimeCommandReport,
    pub snapshot: DeliveredInviteDiscoverySnapshot,
    pub materialized_invite_count: usize,
}

impl DeliveredInviteDiscoveryReport {
    fn applied(
        state: LocalRuntimeState,
        attempted_at_unix_ms: u64,
        relay_package_count: usize,
        materialized_invite_count: usize,
        packages: Vec<DeliveredInviteDiscoveryPackageSnapshot>,
    ) -> Self {
        let command = RuntimeCommandReport::applied(state);
        Self {
            snapshot: DeliveredInviteDiscoverySnapshot::from_report(
                attempted_at_unix_ms,
                &command,
                Some(relay_package_count),
                materialized_invite_count,
                packages,
            ),
            command,
            materialized_invite_count,
        }
    }

    fn unavailable(
        state: LocalRuntimeState,
        attempted_at_unix_ms: u64,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self::unavailable_with_packages(state, attempted_at_unix_ms, reason, None, 0, Vec::new())
    }

    fn unavailable_with_packages(
        state: LocalRuntimeState,
        attempted_at_unix_ms: u64,
        reason: crate::RuntimeDiagnosticErrorClass,
        relay_package_count: Option<usize>,
        materialized_invite_count: usize,
        packages: Vec<DeliveredInviteDiscoveryPackageSnapshot>,
    ) -> Self {
        let command = RuntimeCommandReport::unavailable(state, reason);
        Self {
            snapshot: DeliveredInviteDiscoverySnapshot::from_report(
                attempted_at_unix_ms,
                &command,
                relay_package_count,
                materialized_invite_count,
                packages,
            ),
            command,
            materialized_invite_count,
        }
    }
}

pub use facets_runtime_foundation::runtime_foundation::background_delivery_contracts::{
    DeliveredInviteDiscoveryPackageSnapshot, DeliveredInviteDiscoveryPackageState,
    DeliveredInviteDiscoverySnapshot,
};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn delivered_invite_discovery_snapshot(
        &self,
    ) -> Result<Option<DeliveredInviteDiscoverySnapshot>, crate::SyncGateRefusal> {
        self.invite_orchestration.discovery_snapshot()
    }

    fn record_delivered_invite_discovery_report(&self, report: &DeliveredInviteDiscoveryReport) {
        match self.delivered_invite_discovery_can_record_current_account_snapshot() {
            Ok(can_record) => self
                .invite_orchestration
                .record_discovery_snapshot_if(can_record, &report.snapshot),
            Err(error) => self.diagnostics.record_runtime_local_failure(
                "invite-discovery",
                crate::RuntimeDiagnosticStage::DISCOVERY_SNAPSHOT,
                error.diagnostic_class(),
                true,
            ),
        }
    }

    pub fn clear_delivered_invite_discovery_snapshot(&self) {
        self.invite_orchestration.clear_discovery_snapshot();
    }

    fn delivered_invite_discovery_can_record_current_account_snapshot(
        &self,
    ) -> Result<bool, crate::RuntimeSyncStartError> {
        if !matches!(
            self.authority.state(),
            LocalRuntimeState::LocalStoreOpen
                | LocalRuntimeState::SyncEnrolled
                | LocalRuntimeState::RuntimeMaterialReady
        ) {
            return Ok(false);
        }
        match self.authority.required_account_binding() {
            Ok(_) => Ok(true),
            Err(crate::RuntimeSyncStartError::AccountBindingRequired) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub fn discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles(
        &self,
    ) -> RuntimeCommandReport {
        match self
            .discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles_report()
        {
            Ok(report) => report.command,
            Err(unavailable) => unavailable,
        }
    }

    pub(crate) fn discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles_report(
        &self,
    ) -> Result<DeliveredInviteDiscoveryReport, RuntimeCommandReport> {
        let attempted_at_unix_ms = self.delivered_invite_discovery_attempted_at_unix_ms()?;
        let report = self
            .discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles_report_inner(
                attempted_at_unix_ms,
            );
        self.record_delivered_invite_discovery_report(&report);
        Ok(report)
    }

    fn delivered_invite_discovery_attempted_at_unix_ms(&self) -> Result<u64, RuntimeCommandReport> {
        facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
            self.diagnostics.record_runtime_local_failure(
                "invite-discovery",
                crate::RuntimeDiagnosticStage::DISCOVERY_ATTEMPTED_AT,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                true,
            );
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })
    }

    fn discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles_report_inner(
        &self,
        attempted_at_unix_ms: u64,
    ) -> DeliveredInviteDiscoveryReport {
        let (state, binding) = match self
            .resolve_state_and_binding_for_delivered_invite_discovery(attempted_at_unix_ms)
        {
            Ok(resolved) => resolved,
            Err(report) => return report,
        };
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(config) => config,
            Err(error) => {
                return DeliveredInviteDiscoveryReport::unavailable(
                    state,
                    attempted_at_unix_ms,
                    invite_relay_reason_from_cloud_config_error(error).diagnostic_class(),
                )
            }
        };
        let relay = match self.host.invite_relay_client(configured.relay_config) {
            Ok(client) => client,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_RELAY_CREATE,
                    facets_runtime_foundation::runtime_relay_diagnostic_class(
                        crate::InvitePackageRelayFailure::source_error_class(&error),
                    ),
                    false,
                );
                self.host.record_runtime_relay_failure(
                    "invite-discovery",
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                );
                return DeliveredInviteDiscoveryReport::unavailable(
                    state,
                    attempted_at_unix_ms,
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                );
            }
        };
        let mut relay = crate::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            configured.cloud_session_fence,
            relay,
        );
        self.discover_delivered_space_invites_with_transport_for_binding(
            state,
            binding,
            &mut relay,
            attempted_at_unix_ms,
        )
    }

    pub fn discover_delivered_space_invites_with_transport_report<
        T: crate::InvitePackageRelayTransport,
    >(
        &self,
        relay: &mut T,
    ) -> Result<DeliveredInviteDiscoveryReport, RuntimeCommandReport>
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let attempted_at_unix_ms = self.delivered_invite_discovery_attempted_at_unix_ms()?;
        let report = self.discover_delivered_space_invites_with_transport_report_inner(
            relay,
            attempted_at_unix_ms,
        );
        self.record_delivered_invite_discovery_report(&report);
        Ok(report)
    }

    fn discover_delivered_space_invites_with_transport_report_inner<
        T: crate::InvitePackageRelayTransport,
    >(
        &self,
        relay: &mut T,
        attempted_at_unix_ms: u64,
    ) -> DeliveredInviteDiscoveryReport
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let (state, binding) = match self
            .resolve_state_and_binding_for_delivered_invite_discovery(attempted_at_unix_ms)
        {
            Ok(resolved) => resolved,
            Err(report) => return report,
        };
        self.discover_delivered_space_invites_with_transport_for_binding(
            state,
            binding,
            relay,
            attempted_at_unix_ms,
        )
    }

    fn acknowledge_recorded_admission_rejection<T: crate::InvitePackageRelayTransport>(
        &self,
        relay: &mut T,
        envelope_id: &str,
        acknowledged_at_unix_ms: u64,
    ) -> Result<(), StoreError>
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let mut store = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(store) => store,
            Err(()) => {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
        };
        let recorded = store
            .load_invite_admission_rejection(envelope_id)?
            .is_some();
        drop(store);
        if !recorded {
            return Ok(());
        }
        self.acknowledge_durable_invite_envelope(relay, envelope_id, acknowledged_at_unix_ms, false)
    }

    fn fetch_invite_admission_mailbox_welcome<T: crate::InvitePackageRelayTransport + ?Sized>(
        &self,
        relay: &mut T,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        package: &crate::InviteRelayEnvelopePackage,
    ) -> InviteAdmissionMailboxWelcome
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let already_delivered = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(mut store) => match store.load_delivered_invite_relay_material(&package.envelope_id)
            {
                Ok(material) => {
                    material.is_some_and(|material| material.sealed_admission_welcome.is_some())
                }
                Err(error) => {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                        &error,
                    );
                    let reason = crate::runtime_sync_store_error_class(&error);
                    self.record_invite_admission_mailbox_failure(reason);
                    return InviteAdmissionMailboxWelcome::Unavailable(reason);
                }
            },
            Err(error) => {
                let reason = crate::runtime_sync_access_error_class(
                    &crate::RuntimeStoreAccessError::from(error),
                );
                self.record_invite_admission_mailbox_failure(reason);
                return InviteAdmissionMailboxWelcome::Unavailable(reason);
            }
        };
        if already_delivered {
            return InviteAdmissionMailboxWelcome::AlreadyHeld;
        }
        let plaintext_package_bytes = match self.open_invite_package_for_binding(
            binding,
            &package.envelope_id,
            &package.recipient_claim_handle,
            &package.package_bytes,
        ) {
            Ok(plaintext_package_bytes) => plaintext_package_bytes,
            Err(failure) => {
                let reason = failure.security_failure_diagnostic_class();
                self.record_invite_admission_mailbox_failure(reason);
                return InviteAdmissionMailboxWelcome::Unavailable(reason);
            }
        };
        let mailbox_capability = match self
            .host
            .delivered_invite_admission_mailbox_capability(&plaintext_package_bytes)
        {
            Ok(mailbox_capability) => mailbox_capability,
            Err(failure) => {
                let reason = failure.security_failure_diagnostic_class();
                self.record_invite_admission_mailbox_failure(reason);
                return InviteAdmissionMailboxWelcome::Unavailable(reason);
            }
        };
        match relay.fetch_invite_admission_mailbox(&mailbox_capability) {
            Ok(Some(welcome)) => InviteAdmissionMailboxWelcome::Fetched(welcome),
            Ok(None) => InviteAdmissionMailboxWelcome::NotInMailbox,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "invite-discovery",
                    crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                    &error,
                );
                InviteAdmissionMailboxWelcome::Unavailable(
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                )
            }
        }
    }

    fn record_invite_admission_mailbox_failure(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "invite-discovery",
            crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
            error_class,
            false,
        );
    }

    pub(super) fn acknowledge_durable_invite_envelope<
        T: crate::InvitePackageRelayTransport + ?Sized,
    >(
        &self,
        relay: &mut T,
        envelope_id: &str,
        acknowledged_at_unix_ms: u64,
        admission_completed: bool,
    ) -> Result<(), StoreError>
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let consumed = if admission_completed {
            relay
                .complete_invite_envelope_admission(envelope_id)
                .map(|_| None)
        } else {
            relay.mark_invite_envelope_consumed(envelope_id)
        };
        let consumed_at_unix_ms = match consumed {
            Ok(Some(package)) => package
                .consumed_at_unix_ms
                .and_then(|value| match u64::try_from(value) {
                    Ok(value) => Some(value),
                    Err(std::num::TryFromIntError { .. }) => None,
                })
                .unwrap_or(acknowledged_at_unix_ms),
            Ok(None) => acknowledged_at_unix_ms,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_ENVELOPE_ACK,
                    facets_runtime_foundation::runtime_relay_diagnostic_class(
                        crate::InvitePackageRelayFailure::source_error_class(&error),
                    ),
                    false,
                );
                self.host.record_runtime_relay_failure(
                    "invite-discovery",
                    crate::RuntimeDiagnosticStage::ENVELOPE_ACKNOWLEDGE,
                    &error,
                );
                return Ok(());
            }
        };
        let mut store = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(store) => store,
            Err(()) => {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
        };
        if admission_completed {
            return store.mark_delivered_invite_relay_material_admission_completed(
                envelope_id,
                consumed_at_unix_ms,
            );
        }
        store.mark_delivered_invite_relay_material_consumed(envelope_id, consumed_at_unix_ms)
    }

    fn resolve_state_and_binding_for_delivered_invite_discovery(
        &self,
        attempted_at_unix_ms: u64,
    ) -> Result<
        (
            LocalRuntimeState,
            crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        ),
        DeliveredInviteDiscoveryReport,
    > {
        if let Err(error) = self.host.ensure_local_store_open() {
            return Err(DeliveredInviteDiscoveryReport::unavailable(
                self.authority.state(),
                attempted_at_unix_ms,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    error.diagnostic_class()
                },
            ));
        }
        let state = self.authority.state();
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return Err(DeliveredInviteDiscoveryReport::unavailable(
                    state,
                    attempted_at_unix_ms,
                    error.diagnostic_class(),
                ));
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return Err(DeliveredInviteDiscoveryReport::unavailable(
                state,
                attempted_at_unix_ms,
                error.diagnostic_class(),
            ));
        }
        Ok((state, binding))
    }

    fn discover_delivered_space_invites_with_transport_for_binding<
        T: crate::InvitePackageRelayTransport,
    >(
        &self,
        state: LocalRuntimeState,
        binding: crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        relay: &mut T,
        attempted_at_unix_ms: u64,
    ) -> DeliveredInviteDiscoveryReport
    where
        T::Error: crate::InvitePackageRelayFailure,
    {
        let verified_email_claim_handles = binding.verified_email_claim_handles.clone();
        let mut packages = Vec::new();
        if verified_email_claim_handles.is_empty() {
            packages = match relay.invite_envelope_packages_for_current_account() {
                Ok(packages) => packages,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        crate::RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_ACCOUNT_LIST,
                        facets_runtime_foundation::runtime_relay_diagnostic_class(
                            crate::InvitePackageRelayFailure::source_error_class(&error),
                        ),
                        false,
                    );
                    self.host.record_runtime_relay_failure(
                        "invite-discovery",
                        crate::RuntimeDiagnosticStage::ACCOUNT_PACKAGE_LIST,
                        &error,
                    );
                    return DeliveredInviteDiscoveryReport::unavailable(
                        state,
                        attempted_at_unix_ms,
                        crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                    );
                }
            };
        }
        for claim_handle in verified_email_claim_handles {
            let fetched_packages =
                match relay.invite_envelope_packages_for_claim_handle(&claim_handle) {
                    Ok(packages) => packages,
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            crate::RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_CLAIM_HANDLE_LIST,
                            facets_runtime_foundation::runtime_relay_diagnostic_class(
                                crate::InvitePackageRelayFailure::source_error_class(&error),
                            ),
                            false,
                        );
                        self.host.record_runtime_relay_failure(
                            "invite-discovery",
                            crate::RuntimeDiagnosticStage::CLAIM_HANDLE_PACKAGE_LIST,
                            &error,
                        );
                        return DeliveredInviteDiscoveryReport::unavailable(
                            state,
                            attempted_at_unix_ms,
                            crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                        );
                    }
                };
            for package in fetched_packages {
                if package.recipient_claim_handle != claim_handle {
                    let package_status =
                        DeliveredInviteDiscoveryPackageSnapshot::materialization_failed(
                            &package,
                            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        );
                    return DeliveredInviteDiscoveryReport::unavailable_with_packages(
                        state,
                        attempted_at_unix_ms,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        Some(packages.len() + 1),
                        0,
                        vec![package_status],
                    );
                }
                packages.push(package);
            }
        }
        let mut relay_package_count = packages.len();
        let mut seen_envelopes = std::collections::BTreeSet::new();
        let mut materialized_invite_count = 0usize;
        let mut package_statuses = Vec::new();
        let mut first_package_failure_reason = None;
        for package in packages {
            if !seen_envelopes.insert(package.envelope_id.clone()) {
                continue;
            }
            let uploaded_at_unix_ms = match u64::try_from(package.uploaded_at_unix_ms) {
                Ok(value) => value,
                Err(std::num::TryFromIntError { .. }) => {
                    package_statuses.push(
                        DeliveredInviteDiscoveryPackageSnapshot::materialization_failed(
                            &package,
                            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        ),
                    );
                    first_package_failure_reason
                        .get_or_insert(crate::RuntimeDiagnosticErrorClass::INVITE_INVALID);
                    continue;
                }
            };
            let consumed_at_unix_ms = match package.consumed_at_unix_ms {
                Some(value) => match u64::try_from(value) {
                    Ok(value) => Some(value),
                    Err(std::num::TryFromIntError { .. }) => {
                        package_statuses.push(
                            DeliveredInviteDiscoveryPackageSnapshot::materialization_failed(
                                &package,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                            ),
                        );
                        first_package_failure_reason
                            .get_or_insert(crate::RuntimeDiagnosticErrorClass::INVITE_INVALID);
                        continue;
                    }
                },
                None => None,
            };
            let sealed_admission_welcome = if package.admission_rejection_package_bytes.is_some() {
                None
            } else {
                match self.fetch_invite_admission_mailbox_welcome(relay, &binding, &package) {
                    InviteAdmissionMailboxWelcome::Fetched(welcome) => Some(welcome),
                    InviteAdmissionMailboxWelcome::AlreadyHeld => None,
                    InviteAdmissionMailboxWelcome::NotInMailbox if package.pre_admitted => {
                        relay_package_count -= 1;
                        continue;
                    }
                    InviteAdmissionMailboxWelcome::Unavailable(reason) if package.pre_admitted => {
                        package_statuses.push(
                            DeliveredInviteDiscoveryPackageSnapshot::materialization_failed(
                                &package, reason,
                            ),
                        );
                        first_package_failure_reason.get_or_insert(reason);
                        continue;
                    }
                    InviteAdmissionMailboxWelcome::NotInMailbox
                    | InviteAdmissionMailboxWelcome::Unavailable(_) => None,
                }
            };
            match self.materialize_sealed_delivered_invite_for_discovery(
                &binding,
                &package.envelope_id,
                &package.recipient_claim_handle,
                &package.package_bytes,
                package.admission_rejection_package_bytes.as_deref(),
                sealed_admission_welcome.as_deref(),
                package.pre_admitted,
                uploaded_at_unix_ms,
                consumed_at_unix_ms,
            ) {
                Ok(materialized) => {
                    if materialized {
                        if package.admission_rejection_package_bytes.is_none() {
                            self.host.background_enqueue_invite_received_notification(
                                &package.envelope_id,
                            );
                        }
                        self.host.note_remote_change_pending_presentation();
                        materialized_invite_count += 1;
                        package_statuses.push(
                            DeliveredInviteDiscoveryPackageSnapshot::materialized(&package),
                        );
                    } else {
                        package_statuses.push(
                            DeliveredInviteDiscoveryPackageSnapshot::already_materialized(&package),
                        );
                    }
                    let acknowledged = if package.admission_rejection_package_bytes.is_some() {
                        self.acknowledge_recorded_admission_rejection(
                            relay,
                            &package.envelope_id,
                            attempted_at_unix_ms,
                        )
                    } else {
                        Ok(())
                    };
                    if let Err(error) = acknowledged {
                        return DeliveredInviteDiscoveryReport::unavailable_with_packages(
                            state,
                            attempted_at_unix_ms,
                            crate::RuntimeStoreAccessError::Store(error).diagnostic_class(),
                            Some(relay_package_count),
                            materialized_invite_count,
                            package_statuses,
                        );
                    }
                }
                Err(error) => {
                    package_statuses.push(
                        DeliveredInviteDiscoveryPackageSnapshot::materialization_failed(
                            &package,
                            error.security_failure_diagnostic_class(),
                        ),
                    );
                    let reason = error.security_failure_diagnostic_class();
                    if delivered_invite_discovery_package_is_verified_no_op(reason) {
                        continue;
                    }
                    if delivered_invite_discovery_should_abort_package_iteration(reason) {
                        return DeliveredInviteDiscoveryReport::unavailable_with_packages(
                            state,
                            attempted_at_unix_ms,
                            reason,
                            Some(relay_package_count),
                            materialized_invite_count,
                            package_statuses,
                        );
                    }
                    first_package_failure_reason.get_or_insert(reason);
                }
            }
        }
        self.clear_answered_invite_discovery_waits(attempted_at_unix_ms);
        if let Some(reason) = first_package_failure_reason {
            return DeliveredInviteDiscoveryReport::unavailable_with_packages(
                state,
                attempted_at_unix_ms,
                reason,
                Some(relay_package_count),
                materialized_invite_count,
                package_statuses,
            );
        }
        DeliveredInviteDiscoveryReport::applied(
            state,
            attempted_at_unix_ms,
            relay_package_count,
            materialized_invite_count,
            package_statuses,
        )
    }
}

fn delivered_invite_discovery_package_is_verified_no_op(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> bool {
    reason == crate::RuntimeDiagnosticErrorClass::INVITE_CAPSULE_OPEN_FAILED
}

fn delivered_invite_discovery_should_abort_package_iteration(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> bool {
    use crate::RuntimeDiagnosticErrorClass as Class;
    matches!(
        reason,
        Class::ACCOUNT_BINDING_REQUIRED
            | Class::DEVICE_AUTHORITY_REQUIRED
            | Class::DELIVERED_INVITE_STORE_INVALID
            | Class::DELIVERED_INVITE_STORE_UNAVAILABLE
            | Class::INVITER_IDENTITY_ASSERTION_STORE_UNAVAILABLE
            | Class::STORE_UNAVAILABLE
            | Class::SYSTEM_TIME_UNAVAILABLE
            | Class::TRUST_PIN_STORE_INVALID
            | Class::TRUST_PIN_STORE_UNAVAILABLE
    )
}

#[cfg(feature = "test-support")]
impl DeliveredInviteDiscoveryReport {
    pub fn unavailable_for_test(
        state: LocalRuntimeState,
        attempted_at_unix_ms: u64,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self::unavailable(state, attempted_at_unix_ms, reason)
    }
}
#[cfg(feature = "test-support")]
impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn record_delivered_invite_discovery_report_for_test(
        &self,
        report: &DeliveredInviteDiscoveryReport,
    ) {
        self.record_delivered_invite_discovery_report(report);
    }
}

enum InviteAdmissionMailboxWelcome {
    AlreadyHeld,
    Fetched(Vec<u8>),
    NotInMailbox,
    Unavailable(crate::RuntimeDiagnosticErrorClass),
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn clear_answered_invite_discovery_waits(&self, attempted_at_unix_ms: u64) {
        if let Err(error) = self
            .host
            .clear_answered_invite_space_read_waits(attempted_at_unix_ms)
        {
            self.diagnostics.record_store_error_causes(
                crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                &error,
            );
        }
    }
}
