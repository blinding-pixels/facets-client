use crate::{MemberProfile, MemberProfileToFetch, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait MemberProfileStore: Send {
    fn save_member_profile(
        &mut self,
        profile: MemberProfile,
        fetched_at_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn load_member_profile(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<MemberProfile>, StoreError>;

    fn member_profiles_to_fetch(
        &mut self,
        own_account_subject: &str,
        fetched_before_unix_ms: u64,
    ) -> Result<Vec<MemberProfileToFetch>, StoreError>;

    fn mark_space_member_profiles_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), StoreError>;
}
}
