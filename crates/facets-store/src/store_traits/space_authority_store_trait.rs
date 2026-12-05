use crate::{ensure_space_scope, validate_space_id, StoreError};
use crate::{
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord,
    SpaceAuthorityState, StoredSpaceAuthorityRecord, StoredSpaceCapabilitySnapshot,
    StoredSpaceDeviceAuthorityRecord, StoredSpaceMemberAuthorityRecord,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
#[cfg(any(test, feature = "test-support"))]
pub trait SpaceCapabilityTestStore: Send {
    fn test_fixture_forget_space_member_projection(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        participant_id: &str,
    ) -> Result<(), StoreError>;

    fn test_fixture_total_changes(&mut self) -> Result<u64, StoreError>;
}
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SpaceCapabilityStore: Send {
    fn space_cleanup_status(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        locally_owned: bool,
    ) -> Result<Option<&'static str>, StoreError> {
        if let Some(request) = self.load_space_cleanup_request(space_id)? {
            return Ok(Some(request.state.ui_status()));
        }
        Ok((locally_owned
            && self
                .load_space_authority_record(space_id)?
                .is_some_and(|space| space.authority_state == SpaceAuthorityState::Closed))
        .then_some("in-progress"))
    }

    fn prepare_space_cleanup_request(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<crate::StoredSpaceCleanupRequest, StoreError>;
    fn load_space_cleanup_request(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<crate::StoredSpaceCleanupRequest>, StoreError>;
    fn update_space_cleanup_request(
        &mut self,
        expected: &crate::StoredSpaceCleanupRequest,
        state: crate::SpaceCleanupState,
        outcome: crate::ProviderCleanupOutcome,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<crate::StoredSpaceCleanupRequest, StoreError>;
    fn list_due_space_cleanup_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<facets_sync::SpaceId>, StoreError>;
    fn next_space_cleanup_due_unix_ms(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;
    fn ensure_space_not_closed(&mut self, space_id: & facets_sync :: SpaceId) -> Result<(), StoreError>;

    fn ensure_space_scope_not_closed(&mut self, scope_id: & facets_sync :: ScopeId) -> Result<(), StoreError>;

    fn save_space_authority_record(
        &mut self,
        record: NewSpaceAuthorityRecord,
    ) -> Result<StoredSpaceAuthorityRecord, StoreError>;

    fn load_space_authority_record(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError>;

    fn load_space_authority_record_by_sync(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError>;

    fn list_space_authority_records(
        &mut self,
    ) -> Result<Vec<StoredSpaceAuthorityRecord>, StoreError>;

    fn load_space_authority_record_for_space_and_sync(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError>
    where
        Self: Sized,
    {
        validate_space_id(space_id)?;
        let record = self.load_space_authority_record_by_sync(scope_id, stream_id)?;
        match record {
            Some(record) => {
                ensure_space_scope(
                    Some(space_id),
                    &record.space_id,
                    StoreError::InvalidSpaceAuthorityState { cause: crate::StoreSpaceAuthorityCause::Direct },
                )?;
                Ok(Some(record))
            }
            None => Ok(None),
        }
    }

    fn save_space_member_authority_record(
        &mut self,
        record: NewSpaceMemberAuthorityRecord,
    ) -> Result<StoredSpaceMemberAuthorityRecord, StoreError>;

    fn load_space_member_authority_record(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        participant_id: &str,
    ) -> Result<Option<StoredSpaceMemberAuthorityRecord>, StoreError>;

    fn load_space_member_authority_records(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredSpaceMemberAuthorityRecord>, StoreError>;

    fn save_space_relay_billing_status(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        freeze_reason: Option<facets_sync::RelayFreezeReason>,
        seat_limit: Option<u64>,
        observed_at_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn load_space_relay_billing_status(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<crate::StoredSpaceRelayBillingStatus>, StoreError>;

    fn mark_space_relay_billing_refresh_due(
        &mut self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn save_space_storage_usage(
        &mut self,
        space_id: &facets_sync::SpaceId,
        usage: &facets_sync::relay::transport::object_broker::SpaceStorageUsage,
        observed_at_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn load_space_storage_usage(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::StoredSpaceStorageUsage>, StoreError>;

    fn load_account_pool_storage_used(&mut self) -> Result<Option<u64>, StoreError>;

    fn space_storage_usage_refresh_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError>;

    fn mark_space_storage_usage_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn space_has_seat_parked_invite(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError>;

    fn load_space_member_key_generation(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<u64>, StoreError>;

    fn save_space_member_key_generation(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
        member_key_generation: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn record_space_membership_ended(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
        member_key_generation: u64,
        ended: crate::SpaceAuthorityState,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn load_ended_space_memberships(
        &mut self,
        vault_id: &str,
    ) -> Result<Vec<(facets_sync::SpaceId, crate::SpaceAuthorityState)>, StoreError>;

    fn load_space_directory_publication(
        &mut self,
        account_id: &str,
    ) -> Result<Option<crate::StoredSpaceDirectoryPublication>, StoreError>;

    fn save_space_directory_publication(
        &mut self,
        account_id: &str,
        published_local_entries: &str,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn space_relay_billing_refresh_due(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<bool, StoreError>;


    fn settle_pre_admitted_space_member_acceptance(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        participant_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn save_space_device_authority_record(
        &mut self,
        record: NewSpaceDeviceAuthorityRecord,
    ) -> Result<StoredSpaceDeviceAuthorityRecord, StoreError>;

    fn load_space_device_authority_record(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        device_id: &str,
    ) -> Result<Option<StoredSpaceDeviceAuthorityRecord>, StoreError>;

    fn load_space_device_authority_records(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredSpaceDeviceAuthorityRecord>, StoreError>;

    fn load_space_capability_snapshot(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError>;

    fn load_space_capability_snapshot_by_sync(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError>;
}
}
