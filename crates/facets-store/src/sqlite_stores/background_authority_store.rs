use crate::{
    delete_background_cleanup_marker_from_connection,
    list_all_background_notification_records_from_connection,
    list_all_background_reminder_intents_from_connection,
    list_all_reminder_schedule_registrations_from_connection,
    list_background_cleanup_markers_from_connection,
    load_background_notification_record_from_connection,
    load_reminder_schedule_registration_by_notification_from_connection,
    replace_background_reminder_intents_in_connection,
    upsert_background_cleanup_marker_to_connection,
    upsert_background_notification_record_to_connection,
    upsert_background_notification_record_with_account_notification_to_connection,
    AccountNotification, BackgroundAuthorityStore, NewBackgroundCleanupMarker,
    NewBackgroundNotificationRecord, NewBackgroundReminderIntent, NewReminderScheduleRegistration,
    StoreError, StoredBackgroundCleanupMarker, StoredBackgroundNotificationRecord,
    StoredBackgroundReminderIntent, StoredReminderScheduleRegistration,
};

use super::SqlcipherLocalUpdateStore;

impl BackgroundAuthorityStore for SqlcipherLocalUpdateStore {
    fn replace_space_reminder_intents(
        &mut self,
        space_id: &facets_sync::SpaceId,
        source_sequence: u64,
        source_accepted_epoch: u64,
        client_mutation_id: &facets_crypto::ClientMutationId,
        intents: Vec<NewBackgroundReminderIntent>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::background::replace_space_reminder_intents_in_connection(
            &mut self.connection,
            space_id,
            source_sequence,
            source_accepted_epoch,
            client_mutation_id,
            intents,
        )
    }

    fn replace_background_reminder_intents(
        &mut self,
        space_id: &facets_sync::SpaceId,
        intents: Vec<NewBackgroundReminderIntent>,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError> {
        measure_store_call!();
        replace_background_reminder_intents_in_connection(&mut self.connection, space_id, intents)
    }

    fn current_background_reminder_time(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<(String, bool)>, StoreError> {
        measure_store_call!();
        crate::background::current_background_reminder_time_in_connection(
            &self.connection,
            notification_id,
        )
    }

    fn list_all_background_reminder_intents(
        &mut self,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, StoreError> {
        measure_store_call!();
        list_all_background_reminder_intents_from_connection(&self.connection)
    }

    fn schedule_background_reminder_occurrence(
        &mut self,
        registration: NewReminderScheduleRegistration,
    ) -> Result<StoredReminderScheduleRegistration, StoreError> {
        measure_store_call!();
        crate::background::schedule_background_reminder_occurrence_in_connection(
            &mut self.connection,
            registration,
        )
    }

    fn list_all_reminder_schedule_registrations(
        &mut self,
    ) -> Result<Vec<StoredReminderScheduleRegistration>, StoreError> {
        measure_store_call!();
        list_all_reminder_schedule_registrations_from_connection(&self.connection)
    }

    fn load_reminder_schedule_registration_by_notification(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredReminderScheduleRegistration>, StoreError> {
        measure_store_call!();
        load_reminder_schedule_registration_by_notification_from_connection(
            &self.connection,
            notification_id,
        )
    }

    fn upsert_background_notification_record(
        &mut self,
        notification: NewBackgroundNotificationRecord,
    ) -> Result<StoredBackgroundNotificationRecord, StoreError> {
        measure_store_call!();
        upsert_background_notification_record_to_connection(&mut self.connection, notification)
    }

    fn upsert_background_notification_record_with_account_notification(
        &mut self,
        notification: NewBackgroundNotificationRecord,
        account_notification: AccountNotification,
    ) -> Result<StoredBackgroundNotificationRecord, StoreError> {
        measure_store_call!();
        upsert_background_notification_record_with_account_notification_to_connection(
            &mut self.connection,
            notification,
            &account_notification,
        )
    }

    fn load_background_notification_record(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredBackgroundNotificationRecord>, StoreError> {
        measure_store_call!();
        load_background_notification_record_from_connection(&self.connection, notification_id)
    }

    fn list_all_background_notification_records(
        &mut self,
    ) -> Result<Vec<StoredBackgroundNotificationRecord>, StoreError> {
        measure_store_call!();
        list_all_background_notification_records_from_connection(&self.connection)
    }

    fn upsert_background_cleanup_marker(
        &mut self,
        marker: NewBackgroundCleanupMarker,
    ) -> Result<StoredBackgroundCleanupMarker, StoreError> {
        measure_store_call!();
        upsert_background_cleanup_marker_to_connection(&self.connection, marker)
    }

    fn list_background_cleanup_markers(
        &mut self,
    ) -> Result<Vec<StoredBackgroundCleanupMarker>, StoreError> {
        measure_store_call!();
        list_background_cleanup_markers_from_connection(&self.connection)
    }

    fn delete_background_cleanup_marker(&mut self, marker_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        delete_background_cleanup_marker_from_connection(&mut self.connection, marker_id)
    }
}
