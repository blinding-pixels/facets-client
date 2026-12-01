use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::RuntimeCommandStatus;

pub use facets_runtime_foundation::runtime_foundation::invite_service_outcome_values::{
    AccountInviteObligationsReport, ExpiredInviteSettlementOutcome,
};
pub use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::{
    SpaceInviteIssuance, SpaceInviteIssuanceReport,
};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn run_account_invite_obligations(&self) -> AccountInviteObligationsReport {
        let discovery = self
            .discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles();
        let mut first_unexpected = self.account_invite_discovery_unavailable_reason(&discovery);

        let device_requests =
            self.process_device_admission_request_packages_from_configured_relay();
        first_unexpected = first_unexpected.or_else(|| {
            unexpected_invite_processing_unavailable(
                self,
                crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                device_requests.status,
                device_requests.reason,
                &[crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_AUTHORITY_REQUIRED],
            )
        });

        if let Err(reason) = self.approve_own_account_member_returns() {
            first_unexpected = first_unexpected.or_else(|| {
                unexpected_invite_processing_unavailable(
                    self,
                    crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                    RuntimeCommandStatus::Unavailable,
                    Some(reason.diagnostic_class()),
                    &[crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED],
                )
            });
        }

        let relay_claims = self.process_relay_claim_packages_for_current_authority();
        first_unexpected = first_unexpected.or_else(|| {
            unexpected_invite_processing_unavailable(
                self,
                crate::RuntimeDiagnosticStage::RELAY_CLAIM_PROCESSING,
                relay_claims.command.status,
                relay_claims.command.reason,
                &[crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED],
            )
        });

        let withdrawn = self.withdraw_revoked_invites();

        let pool = self
            .host
            .replenish_recipient_key_package_pool_against_configured_relay();
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                "recipient-key-package-pool",
                crate::RuntimeDiagnosticStage::KEY_PACKAGE_REPLENISHMENT,
                if pool.unavailable_reason.is_some() {
                    "deferred"
                } else {
                    "completed"
                },
                "account",
            ),
        );
        first_unexpected = first_unexpected.or_else(|| {
            unexpected_recipient_key_package_pool_unavailable(
                self,
                self.host.recipient_key_package_pool_operation(),
                pool.unavailable_reason,
            )
        });

        AccountInviteObligationsReport {
            durable_work_created: relay_claims.durable_transition_count > 0 || withdrawn > 0,
            first_unexpected_unavailable_reason: first_unexpected,
            retry: first_unexpected.is_some()
                || pool.unavailable_reason.is_some_and(|reason| {
                    !expected_relay_invite_processing_unavailable(Some(reason))
                }),
        }
    }

    pub fn account_invite_discovery_unavailable_reason(
        &self,
        discovery: &crate::runtime_foundation::command_status::RuntimeCommandReport,
    ) -> Option<&'static str> {
        unexpected_invite_processing_unavailable(
            self,
            crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
            discovery.status,
            discovery.reason,
            &[],
        )
    }
}

fn unexpected_recipient_key_package_pool_unavailable(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    operation: &'static str,
    reason: Option<&'static str>,
) -> Option<&'static str> {
    let reason = reason?;
    let (stage, error_class) = recipient_key_package_pool_diagnostic_coordinate(reason)?;
    runtime.record_runtime_operation_error(
        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
            operation,
            stage,
            error_class,
            true,
        ),
    );
    (error_class == RECIPIENT_KEY_PACKAGE_POOL_FAILED_CLASS).then_some(reason)
}

const RECIPIENT_KEY_PACKAGE_POOL_PENDING_CLASS: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::RECIPIENT_KEY_PACKAGE_POOL_PENDING;
const RECIPIENT_KEY_PACKAGE_POOL_FAILED_CLASS: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::RECIPIENT_KEY_PACKAGE_POOL_FAILED;

fn recipient_key_package_pool_diagnostic_coordinate(
    reason: &'static str,
) -> Option<(
    crate::RuntimeDiagnosticStage,
    crate::RuntimeDiagnosticErrorClass,
)> {
    if expected_relay_invite_processing_unavailable(Some(reason)) {
        return None;
    }
    Some(match reason {
        "identity-assertion-publication-pending" => (
            crate::RuntimeDiagnosticStage::AUTHORITY_READ,
            RECIPIENT_KEY_PACKAGE_POOL_PENDING_CLASS,
        ),
        "relay-unavailable" | "relay-config-invalid" => (
            crate::RuntimeDiagnosticStage::PUBLISH,
            RECIPIENT_KEY_PACKAGE_POOL_PENDING_CLASS,
        ),
        "store-unavailable" => (
            crate::RuntimeDiagnosticStage::PUBLISHED_STATE_PERSISTENCE,
            RECIPIENT_KEY_PACKAGE_POOL_PENDING_CLASS,
        ),
        _ => (
            crate::RuntimeDiagnosticStage::KEY_PACKAGE_GENERATION,
            RECIPIENT_KEY_PACKAGE_POOL_FAILED_CLASS,
        ),
    })
}

fn unexpected_invite_processing_unavailable(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    status: RuntimeCommandStatus,
    reason: Option<crate::RuntimeDiagnosticErrorClass>,
    additional_expected_reasons: &[crate::RuntimeDiagnosticErrorClass],
) -> Option<&'static str> {
    if status != RuntimeCommandStatus::Unavailable
        || expected_relay_invite_processing_unavailable(
            reason.map(crate::RuntimeDiagnosticErrorClass::as_str),
        )
        || additional_expected_reasons
            .iter()
            .any(|expected| reason == Some(*expected))
    {
        return None;
    }
    record_unexpected_invite_processing_unavailable(runtime, stage, reason);
    Some(
        reason
            .unwrap_or(crate::RuntimeDiagnosticErrorClass::UNKNOWN)
            .as_str(),
    )
}

pub(super) fn record_unexpected_invite_processing_unavailable(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    reason: Option<crate::RuntimeDiagnosticErrorClass>,
) {
    runtime.record_runtime_operation_error(
        crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
            stage,
            reason.unwrap_or(crate::RuntimeDiagnosticErrorClass::UNKNOWN),
        ),
    );
}

fn expected_relay_invite_processing_unavailable(reason: Option<&'static str>) -> bool {
    matches!(
        reason,
        Some(
            "facets-relay-url-not-configured"
                | "local-store-not-open"
                | "local-unlock-required"
                | "account-binding-required"
                | "account-verification-required"
                | "account-verification-unavailable"
                | "cloud-session-required"
                | "cloud-session-denied"
                | "cloud-session-expired"
                | "cloud-session-invalid"
                | "cloud-session-unavailable"
                | "facets-relay-config-invalid"
                | "account-link-required"
                | "runtime-error"
                | "runtime-busy"
                | "member-limit-exceeded"
        )
    )
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn account_invite_discovery_unavailable_reason_for_test(
        &self,
        discovery: &crate::runtime_foundation::command_status::RuntimeCommandReport,
    ) -> Option<&'static str> {
        self.account_invite_discovery_unavailable_reason(discovery)
    }
}
