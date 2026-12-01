use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{
    load_document_baseline_epoch_author_binding_from_connection,
    load_space_authority_record_from_connection, load_space_grant_record_from_connection,
    load_sync_authority_state_from_transaction,
    sync_mls_group_held_at_accepted_epoch_in_transaction, validate_space_id, validate_vault_id,
    DocumentBaselineEpochAuthorBinding, DocumentLaneAuthorityGap, SpaceAuthorityState,
    SpaceGrantState, SpaceRole, StoreError, SyncDeviceState, SyncMemberState,
    SyncParticipantPublishAuthority, SPACE_DOCUMENT_LANE_STREAM_PREFIX,
};

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentLanePublisherView {
    pub binding: DocumentBaselineEpochAuthorBinding,
    pub signing_public_key: Vec<u8>,
    pub member_state: SyncMemberState,
    pub member_granted_at_epoch: u64,
    pub member_removed_at_epoch: Option<u64>,
    pub publish_authority: SyncParticipantPublishAuthority,
    pub publish_denied_at_epoch: Option<u64>,
    pub device_granted_at_epoch: u64,
    pub device_revoked_at_epoch: Option<u64>,
}

impl std::fmt::Debug for DocumentLanePublisherView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentLanePublisherView")
            .field("binding", &self.binding)
            .field("signing_public_key", &"redacted")
            .field("member_state", &self.member_state)
            .field("member_granted_at_epoch", &self.member_granted_at_epoch)
            .field("member_removed_at_epoch", &self.member_removed_at_epoch)
            .field("publish_authority", &self.publish_authority)
            .field("publish_denied_at_epoch", &self.publish_denied_at_epoch)
            .field("device_granted_at_epoch", &self.device_granted_at_epoch)
            .field("device_revoked_at_epoch", &self.device_revoked_at_epoch)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentLaneAuthorityView {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub native_stream_id: String,
    pub document_lane_id: String,
    pub native_epoch: u64,
    pub lifecycle_epoch: u64,
    pub space_state: SpaceAuthorityState,
    pub local_grant_state: SpaceGrantState,
    pub local_grant_epoch: u64,
    pub local_participant_id: String,
    pub local_device_id: String,
    pub local_account_device_id: String,
    pub local_role: SpaceRole,
    pub local_member_state: SyncMemberState,
    pub local_member_granted_at_epoch: u64,
    pub local_member_removed_at_epoch: Option<u64>,
    pub local_device_state: SyncDeviceState,
    pub local_device_granted_at_epoch: u64,
    pub local_device_revoked_at_epoch: Option<u64>,
    pub native_group_epoch_held: bool,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub native_authority: crate::SyncStreamAuthorityState,
    pub publisher: Option<DocumentLanePublisherView>,
}

impl std::fmt::Debug for DocumentLaneAuthorityView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentLaneAuthorityView")
            .field("vault_id", &self.vault_id)
            .field("space_id", &self.space_id)
            .field("scope_id", &self.scope_id)
            .field("native_stream_id", &self.native_stream_id)
            .field("document_lane_id", &self.document_lane_id)
            .field("native_epoch", &self.native_epoch)
            .field("lifecycle_epoch", &self.lifecycle_epoch)
            .field("space_state", &self.space_state)
            .field("local_grant_state", &self.local_grant_state)
            .field("local_grant_epoch", &self.local_grant_epoch)
            .field("local_participant_id", &self.local_participant_id)
            .field("local_device_id", &self.local_device_id)
            .field("local_account_device_id", &self.local_account_device_id)
            .field("local_role", &self.local_role)
            .field("local_member_state", &self.local_member_state)
            .field(
                "local_member_granted_at_epoch",
                &self.local_member_granted_at_epoch,
            )
            .field(
                "local_member_removed_at_epoch",
                &self.local_member_removed_at_epoch,
            )
            .field("local_device_state", &self.local_device_state)
            .field(
                "local_device_granted_at_epoch",
                &self.local_device_granted_at_epoch,
            )
            .field(
                "local_device_revoked_at_epoch",
                &self.local_device_revoked_at_epoch,
            )
            .field("native_group_epoch_held", &self.native_group_epoch_held)
            .field("authority_frontier_id", &self.authority_frontier_id)
            .field("frontier_epoch", &self.frontier_epoch)
            .field("native_authority", &"redacted")
            .field("publisher", &self.publisher)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentLaneEntitlement {
    ActiveMember,
    RemovalCutoffReplay,
}

impl DocumentLaneEntitlement {
    fn admits_local_grant(self, grant_state: SpaceGrantState) -> bool {
        match self {
            Self::ActiveMember => grant_state == SpaceGrantState::Active,
            Self::RemovalCutoffReplay => matches!(
                grant_state,
                SpaceGrantState::Active | SpaceGrantState::RemovalPending
            ),
        }
    }
}

impl DocumentLaneAuthorityView {
    pub fn require_active_document_authority(
        &self,
    ) -> Result<&DocumentLanePublisherView, StoreError> {
        self.require_document_authority(DocumentLaneEntitlement::ActiveMember)
    }

    pub fn require_document_authority(
        &self,
        entitlement: DocumentLaneEntitlement,
    ) -> Result<&DocumentLanePublisherView, StoreError> {
        let gap = |gap| Err(StoreError::DocumentLaneAuthorityGap(gap));
        if self.space_state != SpaceAuthorityState::Active {
            return gap(DocumentLaneAuthorityGap::SpaceNotActive);
        }
        if !entitlement.admits_local_grant(self.local_grant_state) {
            return gap(DocumentLaneAuthorityGap::LocalGrantNotEntitled);
        }
        if self.local_member_state != SyncMemberState::Active
            || self.local_device_state != SyncDeviceState::Active
            || self.local_member_removed_at_epoch.is_some()
            || self.local_device_revoked_at_epoch.is_some()
        {
            return gap(DocumentLaneAuthorityGap::LocalMemberNotActive);
        }
        if self.native_epoch == 0 {
            return gap(DocumentLaneAuthorityGap::NativeEpochMissing);
        }
        if self.lifecycle_epoch != self.native_epoch {
            return gap(DocumentLaneAuthorityGap::LifecycleEpochDisagrees);
        }
        if !self.native_group_epoch_held {
            return gap(DocumentLaneAuthorityGap::GroupEpochDisagrees);
        }
        if self.frontier_epoch != self.native_epoch {
            return gap(DocumentLaneAuthorityGap::FrontierEpochDisagrees);
        }
        let Some(publisher) = self.publisher.as_ref() else {
            return gap(DocumentLaneAuthorityGap::PublisherMissing);
        };
        if publisher.binding.epoch != self.native_epoch {
            return gap(DocumentLaneAuthorityGap::PublisherBindingEpochDisagrees);
        }
        if publisher.member_state != SyncMemberState::Active
            || publisher.member_granted_at_epoch > self.native_epoch
            || publisher
                .member_removed_at_epoch
                .is_some_and(|epoch| epoch <= self.native_epoch)
            || publisher.publish_authority == SyncParticipantPublishAuthority::Denied
            || publisher
                .publish_denied_at_epoch
                .is_some_and(|epoch| epoch <= self.native_epoch)
            || publisher.device_granted_at_epoch > self.native_epoch
            || publisher
                .device_revoked_at_epoch
                .is_some_and(|epoch| epoch <= self.native_epoch)
        {
            return gap(DocumentLaneAuthorityGap::PublisherNotEligible);
        }
        Ok(publisher)
    }

    pub fn is_closed(&self) -> bool {
        self.space_state == SpaceAuthorityState::Closed
    }

    pub fn local_removal_epoch(&self) -> Option<u64> {
        self.local_member_removed_at_epoch
            .into_iter()
            .chain(self.local_device_revoked_at_epoch)
            .min()
    }
}

pub(crate) fn load_document_lane_authority_view_from_connection(
    connection: &mut Connection,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<DocumentLaneAuthorityView>, StoreError> {
    validate_vault_id(vault_id)?;
    validate_space_id(space_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
    let view =
        load_document_lane_authority_view_from_transaction(&transaction, vault_id, space_id)?;
    transaction.commit()?;
    Ok(view)
}

pub(crate) fn load_document_lane_authority_view_from_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<DocumentLaneAuthorityView>, StoreError> {
    validate_vault_id(vault_id)?;
    validate_space_id(space_id)?;
    let Some(space) = load_space_authority_record_from_connection(transaction, space_id)? else {
        return Ok(None);
    };
    let native = load_sync_authority_state_from_transaction(
        transaction,
        &space.sync_scope_id,
        &space.sync_stream_id,
    )?
    .ok_or(StoreError::DocumentLaneAuthorityGap(
        DocumentLaneAuthorityGap::NativeAuthorityDisagrees,
    ))?;
    if native.authority.space_id != space.space_id
        || native.authority.scope_id != space.sync_scope_id
        || native.authority.stream_id != space.sync_stream_id
        || native.authority.accepted_epoch != space.accepted_epoch
    {
        return Err(StoreError::DocumentLaneAuthorityGap(
            DocumentLaneAuthorityGap::NativeAuthorityDisagrees,
        ));
    }
    let grant = load_space_grant_record_from_connection(
        transaction,
        vault_id,
        &space.sync_scope_id,
        &space.sync_stream_id,
    )?
    .ok_or(StoreError::DocumentLaneAuthorityGap(
        DocumentLaneAuthorityGap::LocalGrantDisagrees,
    ))?;
    if grant.space_id.as_deref() != Some(space.space_id.as_str())
        || grant.accepted_epoch != native.authority.accepted_epoch
    {
        return Err(StoreError::DocumentLaneAuthorityGap(
            DocumentLaneAuthorityGap::LocalGrantDisagrees,
        ));
    }
    let mut participants = native
        .authority
        .participants
        .iter()
        .filter(|participant| participant.participant_id == grant.participant_id);
    let participant_gap =
        StoreError::DocumentLaneAuthorityGap(DocumentLaneAuthorityGap::LocalParticipantDisagrees);
    let participant = participants.next().ok_or(participant_gap.clone())?;
    if participants.next().is_some()
        || participant.account_subject != grant.account_subject
        || participant.publish_authority == SyncParticipantPublishAuthority::Denied
            && participant.publish_denied_at_epoch.is_none()
    {
        return Err(participant_gap);
    }
    let mut devices = native.authority.devices.iter().filter(|device| {
        device.participant_id == grant.participant_id
            && device.device_id == grant.space_device_label
    });
    let device_gap =
        StoreError::DocumentLaneAuthorityGap(DocumentLaneAuthorityGap::LocalDeviceDisagrees);
    let device = devices.next().ok_or(device_gap.clone())?;
    if devices.next().is_some() {
        return Err(device_gap);
    }
    let publisher_binding = load_document_baseline_epoch_author_binding_from_connection(
        transaction,
        &space.sync_scope_id,
        &space.sync_stream_id,
    )?;
    let publisher = publisher_binding
        .map(|binding| {
            let mut participant_matches =
                native.authority.participants.iter().filter(|candidate| {
                    candidate.participant_id == binding.participant_id
                        && candidate.granted_at_epoch <= binding.epoch
                        && candidate
                            .removed_at_epoch
                            .is_none_or(|epoch| epoch > binding.epoch)
                });
            let member_gap = StoreError::DocumentLaneAuthorityGap(
                DocumentLaneAuthorityGap::PublisherMemberUnmatched,
            );
            let publisher_participant = participant_matches.next().ok_or(member_gap.clone())?;
            if participant_matches.next().is_some() {
                return Err(member_gap);
            }
            let mut matches = native.authority.devices.iter().filter(|candidate| {
                candidate.participant_id == binding.participant_id
                    && candidate.device_id == binding.device_id
                    && candidate.granted_at_epoch <= binding.epoch
                    && candidate
                        .revoked_at_epoch
                        .is_none_or(|epoch| epoch > binding.epoch)
            });
            let device_gap = StoreError::DocumentLaneAuthorityGap(
                DocumentLaneAuthorityGap::PublisherDeviceUnmatched,
            );
            let publisher_device = matches.next().ok_or(device_gap.clone())?;
            if matches.next().is_some() {
                return Err(device_gap);
            }
            Ok(DocumentLanePublisherView {
                binding,
                signing_public_key: publisher_device.signing_public_key.clone(),
                member_state: publisher_participant.member_state,
                member_granted_at_epoch: publisher_participant.granted_at_epoch,
                member_removed_at_epoch: publisher_participant.removed_at_epoch,
                publish_authority: publisher_participant.publish_authority,
                publish_denied_at_epoch: publisher_participant.publish_denied_at_epoch,
                device_granted_at_epoch: publisher_device.granted_at_epoch,
                device_revoked_at_epoch: publisher_device.revoked_at_epoch,
            })
        })
        .transpose()?;
    let native_group_epoch_held = sync_mls_group_held_at_accepted_epoch_in_transaction(
        transaction,
        &space.sync_scope_id,
        &space.sync_stream_id,
    )?;
    let native_authority = native.authority.clone();
    let view = DocumentLaneAuthorityView {
        vault_id: grant.vault_id,
        space_id: space.space_id.clone(),
        scope_id: space.sync_scope_id,
        native_stream_id: space.sync_stream_id,
        document_lane_id: format!("{SPACE_DOCUMENT_LANE_STREAM_PREFIX}{}", space.space_id),
        native_epoch: native_authority.accepted_epoch,
        lifecycle_epoch: space.current_epoch,
        space_state: space.authority_state,
        local_grant_state: grant.grant_state,
        local_grant_epoch: grant.grant_epoch,
        local_participant_id: participant.participant_id.clone(),
        local_device_id: device.device_id.clone(),
        local_account_device_id: grant.local_device_id.clone(),
        local_role: participant.role,
        local_member_state: participant.member_state,
        local_member_granted_at_epoch: participant.granted_at_epoch,
        local_member_removed_at_epoch: participant.removed_at_epoch,
        local_device_state: device.device_state,
        local_device_granted_at_epoch: device.granted_at_epoch,
        local_device_revoked_at_epoch: device.revoked_at_epoch,
        native_group_epoch_held,
        authority_frontier_id: native_authority.authority_frontier_id.clone(),
        frontier_epoch: native_authority.frontier_epoch,
        native_authority,
        publisher,
    };
    Ok(Some(view))
}
