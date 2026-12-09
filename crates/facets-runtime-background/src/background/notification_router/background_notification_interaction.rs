use facets_store::{BackgroundNotificationState, NewBackgroundNotificationRecord};

use super::super::{
    authority::BackgroundWorkspaceAuthority, kernel::BackgroundKernel, BackgroundDenial,
};
use super::persistence::{
    load_background_notification_context, notification_context_snapshot_matches,
    notification_route_path, notification_state_is_terminal, registration_state_is_terminal,
    validate_notification_authority,
};
use super::{BackgroundNotificationRoute, BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT};

impl BackgroundKernel {
    pub(in crate::background) fn notification_dismissed(
        &self,
        notification_id: &str,
    ) -> Result<(), BackgroundDenial> {
        for _ in 0..BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT {
            let (existing_snapshot, registration_snapshot) = {
                let mut store = self
                    .store
                    .background_store_handle_lock()
                    .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_LOCK;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                let existing = store
                    .load_background_notification_record(notification_id)
                    .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                let Some(existing) = existing else {
                    return Ok(());
                };
                let registration = store
                    .load_reminder_schedule_registration_by_notification(notification_id)
                    .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_REGISTRATION_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
                (existing, registration)
            };
            if notification_state_is_terminal(existing_snapshot.notification_state) {
                return Ok(());
            }

            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                let step =
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_LOCK;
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
            let existing = store
                .load_background_notification_record(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            let Some(existing) = existing else {
                return Ok(());
            };
            let current_registration = store
                .load_reminder_schedule_registration_by_notification(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_REGISTRATION_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            if !notification_context_snapshot_matches(
                &existing_snapshot,
                registration_snapshot.as_ref(),
                &existing,
                current_registration.as_ref(),
            ) {
                drop(store);
                continue;
            }
            if notification_state_is_terminal(existing.notification_state) {
                return Ok(());
            }
            if current_registration.as_ref().is_some_and(|registration| {
                registration_state_is_terminal(registration.registration_state)
            }) {
                return Ok(());
            }

            store
                .upsert_background_notification_record(NewBackgroundNotificationRecord {
                    notification_id: existing.notification_id.clone(),
                    reminder_id: existing.reminder_id.clone(),
                    space_id: existing.space_id.clone(),
                    source_project_id: existing.source_project_id.clone(),
                    route_path: existing.route_path.clone(),
                    notification_state: BackgroundNotificationState::Dismissed,
                    delivered_at: existing.delivered_at.clone(),
                    dismissed_at: Some(
                        facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| {let cause=match error{facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_NOT_POSITIVE,};self.store.diagnostics().record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false);BackgroundDenial::Unavailable})?
                            .to_string(),
                    ),
                    clicked_at: None,
                    cancelled_at: None,
                })
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            return Ok(());
        }

        Err({
            self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_CONTEXT_RETRY_EXHAUSTED,false);
            BackgroundDenial::Unavailable
        })
    }

    pub(in crate::background) fn notification_clicked(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        notification_id: &str,
    ) -> Result<BackgroundNotificationRoute, BackgroundDenial> {
        for _ in 0..BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT {
            let (existing_snapshot, registration_snapshot) =
                load_background_notification_context(self, notification_id)?;
            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_LOCK;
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
            let existing = store
                .load_background_notification_record(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                .ok_or_else(|| { self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_RECORD_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_RECORD_MISSING,false); BackgroundDenial::Unavailable })?;
            let current_registration = store
                .load_reminder_schedule_registration_by_notification(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_REGISTRATION_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            if !notification_context_snapshot_matches(
                &existing_snapshot,
                registration_snapshot.as_ref(),
                &existing,
                current_registration.as_ref(),
            ) {
                drop(store);
                continue;
            }
            let grant_epoch = current_registration
                .as_ref()
                .map(|registration| registration.grant_epoch);
            validate_notification_authority(
                &mut store,
                authority,
                existing.space_id.as_ref(),
                grant_epoch,
            )?;

            let route_path = notification_route_path(&existing, current_registration.as_ref())
                .ok_or_else(|| { self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ROUTE_PATH_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ROUTE_PATH_MISSING,false); BackgroundDenial::Unavailable })?;
            match existing.notification_state {
                BackgroundNotificationState::Clicked => {
                    return Ok(BackgroundNotificationRoute {
                        notification_id: notification_id.to_string(),
                        route_path,
                        space_id: existing.space_id,
                    });
                }
                BackgroundNotificationState::Dismissed => {
                    return Err({
                        self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_DISMISSED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_DISMISSED,false);
                        BackgroundDenial::Unavailable
                    });
                }
                BackgroundNotificationState::Cancelled => {
                    return Err({
                        self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_CANCELLED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_CANCELLED,false);
                        BackgroundDenial::Unavailable
                    });
                }
                _ => {}
            }

            let route_space_id = existing.space_id.clone();
            store
                .upsert_background_notification_record(NewBackgroundNotificationRecord {
                    notification_id: existing.notification_id.clone(),
                    reminder_id: existing.reminder_id.clone(),
                    space_id: existing.space_id.clone(),
                    source_project_id: existing.source_project_id.clone(),
                    route_path: Some(route_path.clone()),
                    notification_state: BackgroundNotificationState::Clicked,
                    delivered_at: existing.delivered_at.clone(),
                    dismissed_at: None,
                    clicked_at: Some(
                        facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| {let cause=match error{facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_NOT_POSITIVE,};self.store.diagnostics().record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false);BackgroundDenial::Unavailable})?
                            .to_string(),
                    ),
                    cancelled_at: None,
                })
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            if let Ok(read_at) = super::super::account_notifications::current_iso_timestamp() {
                let _ = store.mark_account_notification_read_if_present(notification_id, &read_at);
            }
            return Ok(BackgroundNotificationRoute {
                notification_id: notification_id.to_string(),
                route_path,
                space_id: route_space_id,
            });
        }

        Err({
            self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_CONTEXT_RETRY_EXHAUSTED,false);
            BackgroundDenial::Unavailable
        })
    }
}
