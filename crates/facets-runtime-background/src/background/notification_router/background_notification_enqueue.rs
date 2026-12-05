use facets_store::{BackgroundNotificationState, NewBackgroundNotificationRecord};

use super::super::{
    account_notifications::{account_notification_row, ProductHomeNotificationDetails},
    authority::BackgroundWorkspaceAuthority,
    kernel::BackgroundKernel,
    types::BackgroundNotificationShowRequest,
    BackgroundDenial,
};
use super::persistence::{
    notification_state_is_terminal, registration_state_is_terminal, validate_notification_authority,
};

impl BackgroundKernel {
    pub(in crate::background) fn background_notification_record_exists(
        &self,
        notification_id: &str,
    ) -> Result<bool, BackgroundDenial> {
        Ok(self
            .store
            .background_store_handle_lock()
            .map_err(|error| {
                let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_EXISTS_LOCK;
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
            })?
            .load_background_notification_record(notification_id)
            .map_err(|error| {
                let step =
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_EXISTS_RECORD_READ;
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
            })?
            .is_some())
    }

    fn enqueue_store_failure(
        &self,
        step: crate::RuntimeDiagnosticErrorClass,
        error: &crate::RuntimeStoreAccessError,
    ) -> BackgroundDenial {
        let diagnostics = self.store.diagnostics();
        diagnostics.record_runtime_local_failure(
            step.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            step,
            false,
        );
        diagnostics.record_store_access_error_causes(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            error,
        );
        diagnostics.record_runtime_local_failure(
            step.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            error.diagnostic_class(),
            error.diagnostic_retryable(),
        );
        BackgroundDenial::Unavailable
    }

    pub(in crate::background) fn enqueue_product_notification(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        notification_id: String,
        space_id: Option<facets_sync::SpaceId>,
        route_path: Option<String>,
        title: String,
        body: String,
        home_details: Option<ProductHomeNotificationDetails>,
    ) -> Result<(), BackgroundDenial> {
        use crate::RuntimeDiagnosticErrorClass as Class;
        let (inbox_changed, active_result) = {
            let mut store = self.store.background_store_handle_lock().map_err(|error| {
                self.enqueue_store_failure(Class::NOTIFICATION_ROUTER_ENQUEUE_LOCK, &error)
            })?;
            validate_notification_authority(&mut store, authority, space_id.as_ref(), None)?;
            let account_notification = match home_details.as_ref() {
                Some(details) => account_notification_row(
                    store.diagnostics(),
                    &notification_id,
                    space_id.as_ref(),
                    route_path.as_deref(),
                    &title,
                    &body,
                    details,
                )?,
                None => None,
            };
            let existing = store
                .load_background_notification_record(&notification_id)
                .map_err(|error| {
                    self.enqueue_store_failure(
                        Class::NOTIFICATION_ROUTER_ENQUEUE_RECORD_READ,
                        &error,
                    )
                })?;
            let insert_inbox_row =
                |store: &mut super::super::store::BackgroundStoreGuard<'_>,
                 row: Option<facets_store::AccountNotification>| {
                    row.map_or(Ok(false), |row| {
                        store.insert_account_notification(row).map_err(|error| {
                            self.enqueue_store_failure(
                                Class::NOTIFICATION_ROUTER_ENQUEUE_HOME_RECORD_WRITE,
                                &error,
                            )
                        })
                    })
                };
            match existing.map(|existing| existing.notification_state) {
                Some(state)
                    if notification_state_is_terminal(state)
                        || state == BackgroundNotificationState::Delivered =>
                {
                    (insert_inbox_row(&mut store, account_notification)?, None)
                }
                existing => {
                    let inbox_changed = if existing == Some(BackgroundNotificationState::Pending) {
                        insert_inbox_row(&mut store, account_notification)?
                    } else {
                        let record = NewBackgroundNotificationRecord {
                            notification_id: notification_id.clone(),
                            reminder_id: None,
                            space_id: space_id.clone(),
                            source_project_id: None,
                            route_path: route_path.clone(),
                            notification_state: BackgroundNotificationState::Pending,
                            delivered_at: None,
                            dismissed_at: None,
                            clicked_at: None,
                            cancelled_at: None,
                        };
                        match account_notification {
                            Some(row) => store
                                .upsert_background_notification_record_with_account_notification(
                                    record, row,
                                )
                                .map(|_| true)
                                .map_err(|error| {
                                    self.enqueue_store_failure(
                                        Class::NOTIFICATION_ROUTER_ENQUEUE_HOME_RECORD_WRITE,
                                        &error,
                                    )
                                })?,
                            None => store
                                .upsert_background_notification_record(record)
                                .map(|_| false)
                                .map_err(|error| {
                                    self.enqueue_store_failure(
                                        Class::NOTIFICATION_ROUTER_ENQUEUE_RECORD_WRITE,
                                        &error,
                                    )
                                })?,
                        }
                    };
                    let registrations =
                        store
                            .list_all_reminder_schedule_registrations()
                            .map_err(|error| {
                                self.enqueue_store_failure(
                                    Class::NOTIFICATION_ROUTER_ENQUEUE_REGISTRATIONS_READ,
                                    &error,
                                )
                            })?;
                    let notifications =
                        store
                            .list_all_background_notification_records()
                            .map_err(|error| {
                                self.enqueue_store_failure(
                                    Class::NOTIFICATION_ROUTER_ENQUEUE_RECORDS_READ,
                                    &error,
                                )
                            })?;
                    (
                        inbox_changed,
                        Some((
                            registrations.iter().any(|stored| {
                                !registration_state_is_terminal(stored.registration_state)
                            }),
                            notifications.iter().any(|stored| {
                                !notification_state_is_terminal(stored.notification_state)
                            }),
                        )),
                    )
                }
            }
        };
        if inbox_changed {
            self.note_home_read_model_dirty();
        }
        let Some((reminder_scheduler_active, notification_router_active)) = active_result else {
            return Ok(());
        };
        self.note_scheduler_flags(reminder_scheduler_active, notification_router_active);
        self.enqueue_show_notification_action(BackgroundNotificationShowRequest {
            notification_id,
            title,
            body,
            route_path,
        });
        Ok(())
    }
}
