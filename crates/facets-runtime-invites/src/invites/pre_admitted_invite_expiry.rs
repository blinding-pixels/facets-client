use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::AccountInviteEntry;
use facets_store::{InviteState, StoredInviteAuthorityRecord};

use crate::{
    diagnostics::RuntimeOperationErrorDiagnostic, RemoveSpaceMemberRequest, RuntimeStoreAccessError,
};

const PRE_ADMITTED_EXPIRY_MUTATION_KIND: &str = "pre-admitted-participant-expiry";

pub(crate) struct UnacceptedPreAdmittedInvite {
    pub(crate) entry: AccountInviteEntry,
    pub(crate) participant_id: String,
    pub(crate) deadline_unix_ms: u64,
}

pub fn is_pre_admitted_expiry_removal(client_mutation_id: &str) -> bool {
    client_mutation_id
        .strip_prefix(PRE_ADMITTED_EXPIRY_MUTATION_KIND)
        .is_some_and(|rest| rest.starts_with(':'))
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn pre_admitted_invite_deadline(
        &self,
        invite_id: &str,
    ) -> Result<Option<(u64, Option<String>)>, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_invite_authority_record(invite_id)
            .map_err(RuntimeStoreAccessError::from)?
            .filter(|invite| invite.invite_state == InviteState::PreAdmitted)
            .map(|invite| {
                (
                    invite.expires_at_unix_ms,
                    invite
                        .intended_recipient_binding
                        .claim_handle
                        .as_deref()
                        .and_then(|handle| handle.strip_prefix("email:"))
                        .map(str::to_string),
                )
            }))
    }

    pub fn pre_admitted_invite_expiry_removal_pending(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        if self
            .lapsed_pre_admitted_invites(space_id, now_unix_ms)?
            .is_empty()
            && self
                .expired_invite_authority_records(space_id, now_unix_ms)?
                .is_empty()
        {
            return Ok(false);
        }
        self.local_device_manages_space_roster(space_id)
    }

    pub fn settle_next_expired_invite_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        space_read_through_unix_ms: Option<u64>,
    ) -> ExpiredInviteSettlementOutcome {
        match self.local_device_manages_space_roster(space_id) {
            Ok(true) => {}
            Ok(false) => {
                return self.record_expired_invite_settlement_failed(
                    crate::RuntimeDiagnosticErrorClass::OWNER_AUTHORITY_REQUIRED,
                )
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_EXPIRY_ROSTER_AUTHORITY,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
                return self.record_expired_invite_settlement_pending(
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            }
        }
        let lapsed = match self.lapsed_pre_admitted_invites(space_id, now_unix_ms) {
            Ok(lapsed) => lapsed,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_EXPIRY_LAPSED_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
                return self.record_expired_invite_settlement_pending(
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            }
        };
        if let Some(invite) = lapsed.first() {
            return self.settle_lapsed_pre_admitted_invite(space_id, invite);
        }
        let expired = match self.expired_invite_authority_records(space_id, now_unix_ms) {
            Ok(expired) => expired,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_EXPIRY_INVITES_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
                return self.record_expired_invite_settlement_pending(
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            }
        };
        if expired.is_empty() {
            return ExpiredInviteSettlementOutcome::NothingExpired;
        }
        let Some(invite) = expired.iter().find(|invite| {
            invite.invite_state == InviteState::Pending
                || space_read_through_unix_ms
                    .is_some_and(|read_through| read_through >= invite.expires_at_unix_ms)
        }) else {
            self.record_expired_invite_settlement_pending(
                crate::RuntimeDiagnosticErrorClass::PRE_ADMITTED_INVITE_EXPIRY_PENDING,
            );
            return ExpiredInviteSettlementOutcome::AwaitingSpaceReadThrough;
        };
        match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => {
                match store.expire_invite_authority_record(&invite.invite_id, now_unix_ms) {
                    Ok(_) => ExpiredInviteSettlementOutcome::Settled,
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_EXPIRY_INVITE_EXPIRE,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                        self.record_expired_invite_settlement_failed(
                            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        )
                    }
                }
            }
            Err(()) => self.record_expired_invite_settlement_pending(
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            ),
        }
    }

    fn settle_lapsed_pre_admitted_invite(
        &self,
        space_id: &facets_sync::SpaceId,
        invite: &UnacceptedPreAdmittedInvite,
    ) -> ExpiredInviteSettlementOutcome {
        if invite.entry.state != facets_runtime_foundation::AccountInviteState::Ended {
            let read = self.read_pre_admitted_acceptance(&invite.entry);
            match (read.command.status, read.command.reason) {
                (crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied, _) => {
                    return ExpiredInviteSettlementOutcome::Settled
                }
                (_, reason)
                    if super::claim_processing::relay_claim_package_failure_is_invite_local(
                        reason.map(crate::RuntimeDiagnosticErrorClass::as_str),
                    ) => {}
                (_, reason) => {
                    return self.record_expired_invite_settlement_pending(
                        reason.unwrap_or(crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE),
                    )
                }
            }
        }
        let participant_id = invite.participant_id.as_str();
        let base_epoch = match self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)
            .and_then(|mut store| {
                store
                    .load_space_capability_snapshot(space_id)
                    .map_err(RuntimeStoreAccessError::from)
            }) {
            Ok(Some(snapshot)) => snapshot.authority.accepted_epoch,
            Ok(None) => {
                return self.record_expired_invite_settlement_pending(
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
            Err(error) => {
                return self.record_expired_invite_settlement_pending({
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        &error,
                    );
                    error.diagnostic_class()
                })
            }
        };
        if let Err(error) = self.host.remove_space_member(RemoveSpaceMemberRequest {
            space_id: space_id.clone(),
            member_id: participant_id.to_string(),
            client_mutation_id: facets_crypto::membership_client_mutation_id(
                PRE_ADMITTED_EXPIRY_MUTATION_KIND,
                space_id.as_str(),
                base_epoch,
                &[participant_id],
            ),
        }) {
            return self.record_expired_invite_settlement_pending({
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    &error,
                );
                error.diagnostic_class()
            });
        }
        ExpiredInviteSettlementOutcome::Settled
    }

    fn lapsed_pre_admitted_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<UnacceptedPreAdmittedInvite>, RuntimeStoreAccessError> {
        let mut invites = self.unaccepted_pre_admitted_invites(Some(space_id))?;
        invites.retain(|invite| {
            invite.entry.state == facets_runtime_foundation::AccountInviteState::Ended
                || invite.deadline_unix_ms <= now_unix_ms
        });
        Ok(invites)
    }

    pub(crate) fn unaccepted_pre_admitted_invites(
        &self,
        space_id: Option<&facets_sync::SpaceId>,
    ) -> Result<Vec<UnacceptedPreAdmittedInvite>, RuntimeStoreAccessError> {
        use facets_runtime_foundation::{AccountInvitesContents, AccountRecordContents};
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let held = AccountInvitesContents::load_held(&mut **store)?;
        Ok(held
            .awaiting_pre_admitted_acceptance(&mut **store, space_id, self.host)
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .map(|(entry, seat)| UnacceptedPreAdmittedInvite {
                entry: entry.clone(),
                deadline_unix_ms: entry.expires_at_unix_ms,
                participant_id: seat.participant_id,
            })
            .collect())
    }

    fn expired_invite_authority_records(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, RuntimeStoreAccessError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_expired_invite_authority_records_for_space(space_id, now_unix_ms)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(super) fn local_device_manages_space_roster(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let grant = self.host.current_local_surface_grant(space_id)?;
        let Some(snapshot) = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_capability_snapshot(space_id)
            .map_err(RuntimeStoreAccessError::from)?
        else {
            return Ok(false);
        };
        Ok(snapshot
            .members
            .iter()
            .find(|member| member.participant_id == grant.participant_id)
            .is_some_and(|member| {
                MembershipLifecycle::resolve_member_access(
                    member,
                    member,
                    snapshot.authority.accepted_epoch,
                )
                .can_manage_roster
            }))
    }

    fn record_expired_invite_settlement_pending(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> ExpiredInviteSettlementOutcome {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::PRE_ADMITTED_INVITE_EXPIRY,
                reason,
                true,
            ),
        );
        ExpiredInviteSettlementOutcome::Pending(reason)
    }

    fn record_expired_invite_settlement_failed(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> ExpiredInviteSettlementOutcome {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::PRE_ADMITTED_INVITE_EXPIRY,
                reason,
                false,
            ),
        );
        ExpiredInviteSettlementOutcome::Failed(reason)
    }
}

pub use facets_runtime_foundation::ExpiredInviteSettlementOutcome;
