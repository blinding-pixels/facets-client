use facets_store::{
    BackgroundCleanupMarkerKind, BackgroundNotificationState, NewBackgroundNotificationRecord,
};

use super::super::{kernel::BackgroundKernel, BackgroundDenial};
use super::persistence::{
    cancelled_notification_from_existing, notification_state_is_terminal,
    registration_state_is_terminal,
};

impl BackgroundKernel {
    pub fn reconcile_restart_state(&self) -> Result<(), BackgroundDenial> {
        if self
            .restart_reconciled()
            .map_err(|()| BackgroundDenial::Unavailable)?
        {
            return Ok(());
        }
        let (reminder_scheduler_active, notification_router_active) = {
            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_LOCK;
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    step,
                    false,
                );
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    {
                        self.store.diagnostics().record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );
                BackgroundDenial::Unavailable
            })?;
            let markers = store.list_background_cleanup_markers().map_err(|error| {
                let step =
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_MARKERS_READ;
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    step,
                    false,
                );
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    {
                        self.store.diagnostics().record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );
                BackgroundDenial::Unavailable
            })?;
            let registrations = store
                .list_all_reminder_schedule_registrations()
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REGISTRATIONS_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                .into_iter()
                .map(|registration| (registration.registration_id.clone(), registration))
                .collect::<std::collections::BTreeMap<_, _>>();
            for marker in markers {
                if marker.marker_kind == BackgroundCleanupMarkerKind::NotificationSession {
                    if let Some(notification) = store
                        .load_background_notification_record(&marker.resource_id)
                        .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                    {
                        if let Some(cancelled_notification) = cancelled_notification_from_existing(
                            store.diagnostics(),
                            notification,
                        )? {
                            store
                                .upsert_background_notification_record(cancelled_notification)
                                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                        }
                    }
                } else if marker.marker_kind == BackgroundCleanupMarkerKind::ReminderRegistration {
                    if let Some(registration) = registrations.get(&marker.resource_id).cloned() {
                        let existing_notification = store
                            .load_background_notification_record(&registration.notification_id)
                            .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                        let cancelled_notification = match existing_notification {
                            Some(notification) => {
                                cancelled_notification_from_existing(store.diagnostics(), notification)?
                            }
                            None => Some(NewBackgroundNotificationRecord {
                                notification_id: registration.notification_id,
                                reminder_id: Some(registration.reminder_id),
                                space_id: Some(registration.space_id),
                                source_project_id: registration.source_project_id,
                                route_path: Some(registration.route_path),
                                notification_state: BackgroundNotificationState::Cancelled,
                                delivered_at: None,
                                dismissed_at: None,
                                clicked_at: None,
                                cancelled_at: Some(
                                    facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| {let cause=match error{facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_NOT_POSITIVE,};self.store.diagnostics().record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false);BackgroundDenial::Unavailable})?
                                        .to_string(),
                                ),
                            }),
                        };
                        if let Some(cancelled_notification) = cancelled_notification {
                            store
                                .upsert_background_notification_record(cancelled_notification)
                                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                        }
                    }
                }
                store
                    .delete_background_cleanup_marker(&marker.marker_id)
                    .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_MARKER_DELETE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            }
            let notifications = store
                .list_all_background_notification_records()
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_RECORDS_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            (
                registrations
                    .values()
                    .any(|stored| !registration_state_is_terminal(stored.registration_state)),
                notifications
                    .iter()
                    .any(|stored| !notification_state_is_terminal(stored.notification_state)),
            )
        };
        self.note_scheduler_flags(reminder_scheduler_active, notification_router_active);
        self.note_restart_reconciled()
            .map_err(|()| BackgroundDenial::Unavailable)?;
        Ok(())
    }
}
