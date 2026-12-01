use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::{
    AccountInviteEntry, AccountInviteState, AccountInvitesContents, AccountRecordContents,
    AccountRecordPublication, AccountRecordPublished, AccountSealedRecordPublicationError,
    RuntimeStoreAccessError, ACCOUNT_INVITE_EXPIRED_RETENTION_MS,
};
use facets_store::{
    InviteRelayPackageUploadKind, InviteRelayPackageUploadStatus, InviteState,
    StoredInviteAuthorityRecord,
};

use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};

fn invite_is_open(state: InviteState) -> bool {
    matches!(
        state,
        InviteState::Pending | InviteState::PreAdmitted | InviteState::Claimed
    )
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub async fn publish_account_invites_async<T>(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(AccountRecordPublished::Settled);
        };
        facets_runtime_foundation::publish_account_record(
            &AccountInvitesPublication {
                invites: self,
                account_subject: binding.account_id,
                now_unix_ms,
            },
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }

    fn hold_issued_invites(
        &self,
        account_subject: &str,
        now_unix_ms: u64,
    ) -> Result<AccountInvitesContents, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let held = AccountInvitesContents::load_held(&mut **store)?;
        let issued = store
            .load_issued_invite_authority_records(
                account_subject,
                now_unix_ms.saturating_sub(ACCOUNT_INVITE_EXPIRED_RETENTION_MS),
            )
            .map_err(RuntimeStoreAccessError::from)?;
        drop(store);
        let mut entries = Vec::new();
        for invite in &issued {
            if let Some(entry) = self.issued_invite_entry(invite)? {
                entries.push(entry);
            }
        }
        let local = held.union_at(&AccountInvitesContents::from_entries(entries), now_unix_ms);
        if local != held {
            local.save_held(
                &mut **self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?,
                false,
            )?;
        }
        Ok(local)
    }

    fn issued_invite_entry(
        &self,
        invite: &StoredInviteAuthorityRecord,
    ) -> Result<Option<AccountInviteEntry>, RuntimeStoreAccessError> {
        let inviter = &invite.inviter_binding;
        let actor = &invite.actor_binding;
        let Some(recipient_claim_handle) = invite.intended_recipient_binding.claim_handle.clone()
        else {
            return Ok(None);
        };
        if actor.participant_id != inviter.participant_id
            || actor.device_id != inviter.device_id
            || actor.account_subject != inviter.account_subject
        {
            return Ok(None);
        }
        let envelope = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_invite_relay_package_uploads_for_invite(&invite.invite_id)
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .find(|upload| {
                upload.package_kind == InviteRelayPackageUploadKind::Envelope
                    && !upload.package_bytes.is_empty()
                    && matches!(
                        upload.status,
                        InviteRelayPackageUploadStatus::Accepted
                            | InviteRelayPackageUploadStatus::AwaitingRecipient
                    )
            });
        let Some(envelope) = envelope else {
            return Ok(None);
        };
        Ok(Some(AccountInviteEntry {
            invite_id: invite.invite_id.clone(),
            space_id: invite.space_id.to_string(),
            role: invite.role,
            accepted_epoch: invite.accepted_epoch,
            authority_event_id: invite.authority_event_id.clone(),
            inviter_participant_id: inviter.participant_id.clone(),
            inviter_device_id: inviter.device_id.clone(),
            inviter_device_binding_id: inviter.device_binding_id.clone(),
            recipient_claim_handle,
            inviter_display_name: envelope.inviter_display_name.clone(),
            expires_at_unix_ms: invite.expires_at_unix_ms,
            envelope_base64: STANDARD.encode(&envelope.package_bytes),
            state: if !invite_is_open(invite.invite_state) {
                AccountInviteState::Ended
            } else if invite.invite_state == InviteState::Claimed {
                AccountInviteState::Accepted
            } else if invite.invite_state == InviteState::PreAdmitted
                || invite.claimed_by_participant_id.is_some()
            {
                AccountInviteState::PreAdmitted
            } else {
                AccountInviteState::Open
            },
        }))
    }

    pub(crate) fn adopt_held_claim_route_invites(
        &self,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeStoreAccessError> {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(());
        };
        let held = AccountInvitesContents::load_held(
            &mut **self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?,
        )?;
        for entry in held.invites.iter().filter(|entry| {
            entry.state == AccountInviteState::Open && entry.expires_at_unix_ms > now_unix_ms
        }) {
            let space_id = facets_sync::SpaceId::from(entry.space_id.as_str());
            match self.host.current_local_surface_grant(&space_id) {
                Ok(grant) if grant.participant_id == entry.inviter_participant_id => {}
                Ok(_) | Err(RuntimeStoreAccessError::SyncGateFailed { .. }) => continue,
                Err(error) => return Err(error),
            }
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if store
                .load_invite_authority_record(&entry.invite_id)
                .map_err(RuntimeStoreAccessError::from)?
                .is_some()
            {
                continue;
            }
            drop(store);
            if !self.local_device_manages_space_roster(&space_id)? {
                continue;
            }
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            match entry
                .sibling_invite(&binding.account_id)
                .and_then(|(record, envelope)| {
                    store.adopt_sibling_issued_invite(record, envelope, now_unix_ms)
                }) {
                Ok(_) => {}
                Err(facets_store::InviteAdmissionError::Store(error)) => return Err(error.into()),
                Err(error) => {
                    drop(store);
                    self.diagnostics.record_invite_error_causes(
                        crate::RuntimeDiagnosticStage::ACCOUNT_INVITES_PUBLICATION,
                        &error,
                    );
                }
            }
        }
        Ok(())
    }
}

struct AccountInvitesPublication<'r, 'a, H: InviteOrchestrationRuntimeHost + ?Sized> {
    invites: &'r RuntimeInviteOrchestration<'a, H>,
    account_subject: String,
    now_unix_ms: u64,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> AccountRecordPublication
    for AccountInvitesPublication<'_, '_, H>
{
    type Contents = AccountInvitesContents;

    fn local_contents(
        &self,
        _: &AccountInvitesContents,
    ) -> Result<AccountInvitesContents, AccountSealedRecordPublicationError> {
        Ok(self
            .invites
            .hold_issued_invites(&self.account_subject, self.now_unix_ms)?)
    }

    fn apply_merged(
        &self,
        merged: &AccountInvitesContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        for entry in &merged.invites {
            let held = self
                .invites
                .store
                .main_store_handle_lock_or_record_unavailable(self.invites.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?
                .load_invite_authority_record(&entry.invite_id)
                .map_err(RuntimeStoreAccessError::from)?;
            if held.is_some_and(|held| {
                entry.state == AccountInviteState::Ended && invite_is_open(held.invite_state)
            }) {
                self.invites
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.invites.diagnostics)
                    .map_err(RuntimeStoreAccessError::Store)?
                    .cancel_invite_authority_record(&entry.invite_id, self.now_unix_ms)
                    .map_err(RuntimeStoreAccessError::from)?;
            }
        }
        let mut store = self
            .invites
            .store
            .main_store_handle_lock_or_record_unavailable(self.invites.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        AccountInvitesContents::load_held(&mut **store)?
            .union_at(merged, self.now_unix_ms)
            .save_held(&mut **store, false)?;
        self.invites
            .host
            .owe_account_checks_in(&mut **store, &[facets_store::AccountCheck::InviteInbox])?;
        Ok(())
    }
}
