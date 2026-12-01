use crate::StoreError;
use crate::{NewLocalProfileAvatarAsset, StoredLocalProfileAvatarAsset};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait LocalProfileAvatarStore: Send {
    fn save_local_profile_avatar_asset(
        &mut self,
        asset: NewLocalProfileAvatarAsset,
    ) -> Result<StoredLocalProfileAvatarAsset, StoreError>;

    fn load_local_profile_avatar_asset(
        &mut self,
        account_id: &str,
    ) -> Result<Option<StoredLocalProfileAvatarAsset>, StoreError>;

    fn delete_local_profile_avatar_asset(&mut self, account_id: &str) -> Result<(), StoreError>;
}
}
