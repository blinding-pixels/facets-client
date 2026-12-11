use crate::{AccountNotification, StoreError};
use crate::{
    NewBackgroundCleanupMarker, NewBackgroundNotificationRecord, NewBackgroundReminderIntent,
    NewReminderScheduleRegistration, StoredBackgroundCleanupMarker,
    StoredBackgroundNotificationRecord, StoredBackgroundReminderIntent,
    StoredReminderScheduleRegistration,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait BackgroundAuthorityStore: Send {
    fn replace_space_reminder_intents(
        &mut self,
        space_id: &facets_sync::SpaceId,
        source_sequence: u64,
        source_accepted_epoch: u64,
        client_mutation_id: &facets_crypto::ClientMutationId,
        intents: Vec<NewBackgroundReminderIntent>,
    ) -> Result<(), StoreError>;

    fn replace_background_reminder_intents(
        &mut self,
        space_id: &facets_sync::SpaceId,
        intents: Vec<NewBackgroundReminderIntent>,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError>;

    fn current_background_reminder_time(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<(String, bool)>, StoreError>;

    fn list_all_background_reminder_intents(
        &mut self,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError>;

    fn schedule_background_reminder_occurrence(
        &mut self,
        registration: NewReminderScheduleRegistration,
    ) -> Result<StoredReminderScheduleRegistration, StoreError>;

    fn list_all_reminder_schedule_registrations(
        &mut self,
    ) -> Result<Vec<StoredReminderScheduleRegistration>, StoreError>;

    fn load_reminder_schedule_registration_by_notification(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredReminderScheduleRegistration>, StoreError>;

    fn upsert_background_notification_record(
        &mut self,
        notification: NewBackgroundNotificationRecord,
    ) -> Result<StoredBackgroundNotificationRecord, StoreError>;

    fn upsert_background_notification_record_with_account_notification(
        &mut self,
        notification: NewBackgroundNotificationRecord,
        account_notification: AccountNotification,
    ) -> Result<StoredBackgroundNotificationRecord, StoreError>;

    fn load_background_notification_record(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredBackgroundNotificationRecord>, StoreError>;

    fn list_all_background_notification_records(
        &mut self,
    ) -> Result<Vec<StoredBackgroundNotificationRecord>, StoreError>;

    fn upsert_background_cleanup_marker(
        &mut self,
        marker: NewBackgroundCleanupMarker,
    ) -> Result<StoredBackgroundCleanupMarker, StoreError>;

    fn list_background_cleanup_markers(
        &mut self,
    ) -> Result<Vec<StoredBackgroundCleanupMarker>, StoreError>;

    fn delete_background_cleanup_marker(&mut self, marker_id: &str) -> Result<(), StoreError>;
}
}
