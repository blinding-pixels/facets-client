use super::projection::{member_is_visible, resolve_current_member};
use super::ProjectedSpaceAuthority;
use super::SpacesReadModelRuntimeHost;
use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;

impl<H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'_, H> {
    pub fn project_current_space_authority(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<ProjectedSpaceAuthority, RuntimeStoreAccessError> {
        let grant = self.host.current_local_surface_grant(space_id)?;
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                },
            )?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let snapshot = store
            .load_space_capability_snapshot(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SpaceCapabilityRequired,
                ),
            })?;
        let current_member = resolve_current_member(
            &snapshot,
            &binding.account_id,
            Some(grant.participant_id.as_str()),
        )
        .ok_or(RuntimeStoreAccessError::SyncGateFailed {
            state: lock_error_state,
            reason: crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::SpaceCapabilityMismatch,
            ),
        })?;

        Ok(ProjectedSpaceAuthority {
            closure_pending:
                facets_runtime_foundation::membership_policy::MembershipLifecycle::space_closure_pending_in_store(
                    store.as_mut(),
                    space_id,
                )?,
            document_install_pending: store
                .load_document_join_install(space_id)
                .map_err(RuntimeStoreAccessError::from)?
                .is_some(),
            current_participant_id: current_member.participant_id.clone(),
            current_role: current_member.role,
            read_access_kind: LocalSpaceReadAccessKind::ActiveMember,
            snapshot,
        })
    }

    pub fn begin_manual_verification_for_space_member(
        &self,
        request: BeginManualVerificationForMemberRequest,
    ) -> BeginManualVerificationReport {
        let state = self.authority.state();
        if request.space_id.trim().is_empty() || request.member_id.trim().is_empty() {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        let authority = match self.project_current_space_authority(&request.space_id) {
            Ok(authority) => authority,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "manual-verification",
                    crate::RuntimeDiagnosticStage::AUTHORITY_READ,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::AUTHORITY_READ,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );
                return BeginManualVerificationReport::unavailable(
                    state,
                    manual_verification_space_reason(error.reason()),
                );
            }
        };
        if request.member_id == authority.current_participant_id {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        let Some(member) = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == request.member_id)
            .filter(|member| {
                member_is_visible(member, authority.snapshot.authority.accepted_epoch)
            })
        else {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SPACE_MEMBER_NOT_FOUND,
            );
        };
        let binding = match self.authority.lock_account_binding() {
            Ok(binding) => binding.clone(),
            Err(std::sync::PoisonError { .. }) => None,
        };
        let Some(binding) = binding else {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
            );
        };
        let presentation = {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return BeginManualVerificationReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            };
            self.host
                .read_model_member_presentation(store.as_mut(), &binding, member)
        };
        let presentation = match presentation {
            Ok(presentation) => presentation,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "manual-verification",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                    false,
                );
                return BeginManualVerificationReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            }
        };

        self.host
            .begin_manual_verification(BeginManualVerificationRequest {
                peer_account_id: member.account_subject.clone(),
                peer_display_name: presentation.display_name(),
            })
    }
}

fn manual_verification_space_reason(reason: &str) -> crate::RuntimeDiagnosticErrorClass {
    use crate::RuntimeDiagnosticErrorClass as Class;
    [
        ("workspace-grant-mismatch", Class::SPACE_GRANT_MISMATCH),
        ("surface-accepted-epoch-stale", Class::STALE_AUTHORITY),
        (
            "space-capability-required",
            Class::SPACE_AUTHORITY_UNAVAILABLE,
        ),
        (
            "space-capability-mismatch",
            Class::SPACE_AUTHORITY_UNAVAILABLE,
        ),
        ("local-store-not-open", Class::LOCAL_STORE_NOT_OPEN),
        ("store-unavailable", Class::STORE_UNAVAILABLE),
    ]
    .into_iter()
    .find_map(|(native, public)| (reason == native).then_some(public))
    .unwrap_or(Class::MANUAL_VERIFICATION_UNAVAILABLE)
}
use crate::{
    BeginManualVerificationForMemberRequest, BeginManualVerificationReport,
    BeginManualVerificationRequest, RuntimeSpacesReadModel, RuntimeStoreAccessError,
};
