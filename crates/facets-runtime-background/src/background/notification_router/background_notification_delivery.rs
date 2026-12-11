use facets_store::{BackgroundNotificationState, NewBackgroundNotificationRecord};

use super::super::{
    authority::BackgroundWorkspaceAuthority,
    kernel::BackgroundKernel,
    types::{BackgroundNotificationPresentation, BackgroundReminderDeliveryRequest},
    BackgroundDenial,
};
use super::persistence::{
    load_background_notification_context, notification_context_snapshot_matches,
    notification_state_is_terminal, registration_state_is_terminal,
    validate_delivery_authority_for_presentation, validate_notification_authority,
};
use super::BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT;

impl BackgroundKernel {
    pub(in crate::background) fn notification_delivered_for_presentation(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        notification_id: &str,
        presentation: BackgroundNotificationPresentation,
        delivered_at_unix_ms: u64,
    ) -> Result<(), BackgroundDenial> {
        for _ in 0..BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT {
            let (existing_snapshot, registration_snapshot) =
                load_background_notification_context(self, notification_id)?;
            if notification_state_is_terminal(existing_snapshot.notification_state) {
                return Ok(());
            }
            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                let step =
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_LOCK;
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
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                .ok_or_else(|| { self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_RECORD_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_RECORD_MISSING,false); BackgroundDenial::Unavailable })?;
            let current_registration = store
                .load_reminder_schedule_registration_by_notification(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_REGISTRATION_READ;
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
            let (space_id, grant_epoch) = match current_registration.as_ref() {
                Some(registration) => {
                    (Some(&registration.space_id), Some(registration.grant_epoch))
                }
                None => (existing.space_id.as_ref(), None),
            };
            validate_delivery_authority_for_presentation(
                &mut store,
                authority,
                space_id,
                grant_epoch,
                presentation,
            )?;

            let delivered_at = match existing.delivered_at.clone() {
                Some(delivered_at) => Some(delivered_at),
                None => Some(delivered_at_unix_ms.to_string()),
            };

            store
                .upsert_background_notification_record(NewBackgroundNotificationRecord {
                    notification_id: existing.notification_id.clone(),
                    reminder_id: existing.reminder_id.clone(),
                    space_id: existing.space_id.clone(),
                    source_project_id: existing.source_project_id.clone(),
                    route_path: existing.route_path.clone(),
                    notification_state: BackgroundNotificationState::Delivered,
                    delivered_at,
                    dismissed_at: None,
                    clicked_at: None,
                    cancelled_at: None,
                })
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            return Ok(());
        }

        Err({
            self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_CONTEXT_RETRY_EXHAUSTED,false);
            BackgroundDenial::Unavailable
        })
    }

    pub(in crate::background) fn reminder_delivery_request(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        notification_id: &str,
        title: &str,
        clock: &crate::AlertClock,
    ) -> Result<Option<BackgroundReminderDeliveryRequest>, BackgroundDenial> {
        let mut store = self.store.background_store_handle_lock().map_err(|error| {
            let step =
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCK;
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
            .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
            .ok_or_else(|| { self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_DELIVERY_RECORD_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_DELIVERY_RECORD_MISSING,false); BackgroundDenial::Unavailable })?;
        let registration = store
            .load_reminder_schedule_registration_by_notification(notification_id)
            .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_REGISTRATION_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
        if notification_state_is_terminal(existing.notification_state) {
            return Ok(None);
        }
        if registration.as_ref().is_some_and(|registration| {
            registration_state_is_terminal(registration.registration_state)
        }) {
            return Ok(None);
        }
        let Some(registration) = registration.as_ref() else {
            return Ok(None);
        };
        let Some((intent_time, repeats)) = store
            .current_background_reminder_time(notification_id)
            .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_INTENT_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
        else {
            return Ok(None);
        };
        let presentation = match validate_notification_authority(
            &mut store,
            authority,
            Some(&registration.space_id),
            Some(registration.grant_epoch),
        ) {
            Ok(()) => BackgroundNotificationPresentation::Full,
            Err(denial)
                if authority.runtime_state()
                    == crate::runtime_foundation::command_status::LocalRuntimeState::Locked =>
            {
                let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCKED_AUTHORITY;
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    step,
                    false,
                );
                self.store.diagnostics().record_runtime_local_failure(
                    step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    denial.diagnostic_class(),
                    false,
                );
                BackgroundNotificationPresentation::LockedMetadata
            }
            Err(denial) => return Err(denial),
        };
        let kind = crate::AlertKind::of(&registration.reminder_id).0;
        let space = match presentation {
            BackgroundNotificationPresentation::Full => store
                .list_reminder_space_names()
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_SPACE_NAME_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                .remove(&registration.space_id)
                .unwrap_or_default(),
            BackgroundNotificationPresentation::LockedMetadata => String::new(),
        };
        let snoozed = super::super::reminder_scheduler::is_snoozed(&registration.registration_id);
        let item_time = if snoozed {
            intent_time
        } else {
            registration.remind_at.clone()
        };
        let at = super::super::reminder_recurrence::instant(&item_time)
            .map_err(|error| { let error = crate::RuntimeStoreAccessError::from(error); let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_INTENT_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
        let notification = crate::Notification::Timed(crate::Timed {
            kind,
            title: title.to_string(),
            space,
            at,
            dated: !(snoozed && repeats),
            shown_at: super::super::reminder_recurrence::now(),
            clock: clock.clone(),
        });
        let words = match presentation {
            BackgroundNotificationPresentation::Full => notification.present(),
            BackgroundNotificationPresentation::LockedMetadata => notification.locked(),
        };
        Ok(Some(BackgroundReminderDeliveryRequest {
            notification_id: notification_id.to_string(),
            title: words.title,
            subtitle: words.subtitle,
            body: words.body,
            category: words.category,
            presentation,
        }))
    }

    pub(in crate::background) fn product_notification_ready(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        notification_id: &str,
    ) -> Result<bool, BackgroundDenial> {
        let mut store = self.store.background_store_handle_lock().map_err(|error| {
            let step =
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PRODUCT_READINESS_LOCK;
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
        let Some(notification) = store
            .load_background_notification_record(notification_id)
            .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PRODUCT_READINESS_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
        else {
            return Ok(false);
        };
        if notification.notification_state != BackgroundNotificationState::Pending {
            return Ok(false);
        }
        validate_notification_authority(
            &mut store,
            authority,
            notification.space_id.as_ref(),
            None,
        )?;
        Ok(true)
    }

    pub(in crate::background) fn notification_provider_denied(
        &self,
        notification_id: &str,
    ) -> Result<(), BackgroundDenial> {
        for _ in 0..BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT {
            let (existing_snapshot, registration_snapshot) =
                load_background_notification_context(self, notification_id)?;
            if notification_state_is_terminal(existing_snapshot.notification_state) {
                return Ok(());
            }

            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                let step =
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_LOCK;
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
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_READ;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?
                .ok_or_else(|| { self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_RECORD_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_RECORD_MISSING,false); BackgroundDenial::Unavailable })?;
            let current_registration = store
                .load_reminder_schedule_registration_by_notification(notification_id)
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_REGISTRATION_READ;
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

            let cancelled_at = facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| {let cause=match error{facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_NOT_POSITIVE,};self.store.diagnostics().record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false);BackgroundDenial::Unavailable})?
                .to_string();
            store
                .upsert_background_notification_record(NewBackgroundNotificationRecord {
                    notification_id: existing.notification_id.clone(),
                    reminder_id: existing.reminder_id.clone(),
                    space_id: existing.space_id.clone(),
                    source_project_id: existing.source_project_id.clone(),
                    route_path: existing.route_path.clone(),
                    notification_state: BackgroundNotificationState::Cancelled,
                    delivered_at: existing.delivered_at.clone(),
                    dismissed_at: None,
                    clicked_at: None,
                    cancelled_at: Some(cancelled_at),
                })
                .map_err(|error| { let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_WRITE;
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, step, false,
 );
 self.store.diagnostics().record_runtime_local_failure(
 step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.store.diagnostics().record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, error.diagnostic_retryable(),
 ); BackgroundDenial::Unavailable })?;
            return Ok(());
        }

        Err({
            self.store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_CONTEXT_RETRY_EXHAUSTED,false);
            BackgroundDenial::Unavailable
        })
    }
}
