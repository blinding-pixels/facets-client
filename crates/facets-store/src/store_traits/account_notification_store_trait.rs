use crate::{AccountNotification, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait AccountNotificationStore: Send {
    fn list_account_notifications(&mut self) -> Result<Vec<AccountNotification>, StoreError>;

    fn insert_account_notification(
        &mut self,
        notification: AccountNotification,
    ) -> Result<bool, StoreError>;

    fn mark_account_notification_read(
        &mut self,
        notification_id: &str,
        read_at: &str,
    ) -> Result<(), StoreError>;

    fn merge_account_notifications(
        &mut self,
        notifications: &[AccountNotification],
    ) -> Result<(Vec<String>, bool), StoreError>;
}
}
