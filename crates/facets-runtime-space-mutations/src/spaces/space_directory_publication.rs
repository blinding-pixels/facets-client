use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::AccountSealedRecordKind;
use facets_store::{SpaceGrantState, SpaceMembershipState};

use super::{RuntimeSpaces, SpacesRuntimeHost};
use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::{
    AccountRecordContents, AccountRecordPublication, AccountRecordPublished,
    AccountSealedRecordPublicationError, AsyncMembershipReconciliationTransport,
    RuntimeDiagnosticErrorClass, SpaceDirectoryContents, SpaceDirectoryEntry,
    SpaceDirectoryEntryState,
};

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub async fn publish_space_directory_async<T>(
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
        let (current, published, published_view, departed, ended) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(crate::RuntimeStoreAccessError::Store)?;
            let mut current = Vec::new();
            for grant in store.load_space_grant_records(&binding.vault_id)? {
                let Some(space_id) = grant.space_id.clone() else {
                    continue;
                };
                if !matches!(
                    grant.grant_state,
                    SpaceGrantState::Active
                        | SpaceGrantState::Paused
                        | SpaceGrantState::RemovalPending
                ) || current
                    .iter()
                    .any(|entry: &SpaceDirectoryEntry| entry.space_id == space_id.as_str())
                {
                    continue;
                }
                let Some(member) =
                    store.load_space_member_authority_record(&space_id, &grant.participant_id)?
                else {
                    continue;
                };
                let Some(member_key_generation) =
                    store.load_space_member_key_generation(&binding.vault_id, &space_id)?
                else {
                    continue;
                };
                let Some(latest_epoch) =
                    store.load_latest_sync_keying_epoch(&grant.scope_id, &grant.stream_id)?
                else {
                    continue;
                };
                let return_recipient =
                    match super::space_directory_return_recipient::return_recipient_for_epoch(
                        &latest_epoch.epoch,
                    ) {
                        Ok(return_recipient) => return_recipient,
                        Err(error) => {
                            self.return_recipient_unavailable(error);
                            continue;
                        }
                    };
                current.push(SpaceDirectoryEntry {
                    space_id: space_id.as_str().to_string(),
                    participant_id: grant.participant_id.clone(),
                    member_key_generation,
                    role: member.role.as_str().to_string(),
                    state: SpaceDirectoryEntryState::Active,
                    membership_epoch: member.granted_at_epoch,
                    return_recipient_epoch: return_recipient.epoch,
                    return_recipient_public_key_base64: STANDARD
                        .encode(&return_recipient.public_key),
                    updated_at_unix_ms: now_unix_ms,
                });
            }
            let published = store.load_space_directory_publication(&binding.account_id)?;
            let published_view = match &published {
                Some(published) => {
                    SpaceDirectoryContents::decode(published.published_local_entries.as_bytes())
                        .map_err(|error| self.directory_contents_unreadable(error))?
                }
                None => SpaceDirectoryContents::default(),
            };
            let mut departed = std::collections::BTreeSet::new();
            for known in &published_view.entries {
                if current.iter().any(|entry| entry.space_id == known.space_id) {
                    continue;
                }
                let space_id = facets_sync::SpaceId::from(known.space_id.clone());
                if store
                    .load_space_member_authority_record(&space_id, &known.participant_id)?
                    .is_some_and(|member| member.membership_state == SpaceMembershipState::Revoked)
                {
                    departed.insert(known.space_id.clone());
                }
            }
            let ended = store.load_ended_space_memberships(&binding.vault_id)?;
            (current, published, published_view, departed, ended)
        };
        crate::publish_account_record(
            &SpaceDirectoryPublication {
                spaces: self,
                account_id: binding.account_id,
                local_view: local_directory_view(&published_view, current, &departed, now_unix_ms),
                ever_published: published.is_some(),
                ended,
                now_unix_ms,
            },
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }

    fn directory_contents_unreadable(
        &self,
        _: serde_json::Error,
    ) -> AccountSealedRecordPublicationError {
        crate::record_account_record_refusal(
            self.diagnostics,
            AccountSealedRecordKind::SpaceDirectory,
            RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_CONTENTS_UNREADABLE,
        )
    }

    fn directory_text_unreadable(
        &self,
        _: std::string::FromUtf8Error,
    ) -> AccountSealedRecordPublicationError {
        crate::record_account_record_refusal(
            self.diagnostics,
            AccountSealedRecordKind::SpaceDirectory,
            RuntimeDiagnosticErrorClass::SPACE_DIRECTORY_TEXT_UNREADABLE,
        )
    }

    fn return_recipient_unavailable(&self, error: facets_crypto::EnvelopeCryptoError) {
        self.record_directory_refusal(
            facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
        );
        self.record_directory_refusal(
            RuntimeDiagnosticErrorClass::SPACE_DIRECTORY_RETURN_RECIPIENT_UNAVAILABLE,
        );
    }

    fn record_directory_refusal(&self, error_class: RuntimeDiagnosticErrorClass) {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::local_for_operation(
                "product-sync",
                crate::RuntimeDiagnosticStage::SPACE_DIRECTORY_PUBLICATION,
                error_class,
                true,
            ),
        );
    }
}

struct SpaceDirectoryPublication<'r, 'a, H: SpacesRuntimeHost + ?Sized> {
    spaces: &'r RuntimeSpaces<'a, H>,
    account_id: String,
    local_view: SpaceDirectoryContents,
    ever_published: bool,
    ended: Vec<(facets_sync::SpaceId, facets_store::SpaceAuthorityState)>,
    now_unix_ms: u64,
}

impl<H: SpacesRuntimeHost + ?Sized> AccountRecordPublication
    for SpaceDirectoryPublication<'_, '_, H>
{
    type Contents = SpaceDirectoryContents;

    fn local_contents(
        &self,
        remote: &SpaceDirectoryContents,
    ) -> Result<SpaceDirectoryContents, AccountSealedRecordPublicationError> {
        let ended_entries = remote
            .entries
            .iter()
            .filter(|known| {
                known.state == SpaceDirectoryEntryState::Active
                    && self
                        .ended
                        .iter()
                        .any(|(space_id, _)| space_id.as_str() == known.space_id)
                    && !self
                        .local_view
                        .entries
                        .iter()
                        .any(|entry| entry.space_id == known.space_id)
            })
            .map(|known| SpaceDirectoryEntry {
                state: SpaceDirectoryEntryState::Left,
                updated_at_unix_ms: self.now_unix_ms,
                ..known.clone()
            })
            .collect::<Vec<_>>();
        Ok(SpaceDirectoryContents::from_entries(
            self.local_view.entries.iter().cloned().chain(ended_entries),
        ))
    }

    fn apply_merged(
        &self,
        _: &SpaceDirectoryContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        Ok(())
    }

    fn stored(
        &self,
        local: &SpaceDirectoryContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let encoded = String::from_utf8(
            local
                .encode()
                .map_err(|error| self.spaces.directory_contents_unreadable(error))?,
        )
        .map_err(|error| self.spaces.directory_text_unreadable(error))?;
        self.spaces
            .store
            .main_store_handle_lock_or_record_unavailable(self.spaces.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?
            .save_space_directory_publication(&self.account_id, &encoded, self.now_unix_ms)?;
        Ok(())
    }

    fn store_even_if_unchanged(&self) -> bool {
        !self.ever_published
    }
}

fn local_directory_view(
    published: &SpaceDirectoryContents,
    current: Vec<SpaceDirectoryEntry>,
    departed: &std::collections::BTreeSet<String>,
    now_unix_ms: u64,
) -> SpaceDirectoryContents {
    let mut entries = Vec::with_capacity(current.len() + published.entries.len());
    for entry in current {
        let unchanged = published.entries.iter().find(|known| {
            known.space_id == entry.space_id
                && known.participant_id == entry.participant_id
                && known.role == entry.role
                && known.return_recipient_epoch == entry.return_recipient_epoch
                && known.state == SpaceDirectoryEntryState::Active
        });
        entries.push(match unchanged {
            Some(known) => known.clone(),
            None => entry,
        });
    }
    for known in &published.entries {
        if entries.iter().any(|entry| entry.space_id == known.space_id) {
            continue;
        }
        entries.push(match (known.state, departed.contains(&known.space_id)) {
            (SpaceDirectoryEntryState::Active, true) => SpaceDirectoryEntry {
                state: SpaceDirectoryEntryState::Left,
                updated_at_unix_ms: now_unix_ms,
                ..known.clone()
            },
            _ => known.clone(),
        });
    }
    SpaceDirectoryContents::from_entries(entries)
}
