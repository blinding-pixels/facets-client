use std::sync::Arc;

use facets_store::{
    AccountNotification, NewBackgroundCleanupMarker, NewBackgroundNotificationRecord,
    NewReminderScheduleRegistration, StoredBackgroundCleanupMarker,
    StoredBackgroundNotificationRecord, StoredBackgroundReminderIntent,
    StoredReminderScheduleRegistration,
};

use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{LocalStoreHandle, RuntimeStoreAccessError};

use super::authority::BackgroundWorkspaceAuthority;

pub struct BackgroundStoreHandle {
    shared: LocalStoreHandle,
    diagnostics: std::sync::Arc<facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
}

pub(super) struct BackgroundStoreGuard<'a> {
    store: crate::bootstrap::main_store_access::MainStoreGuard<'a>,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
}

impl BackgroundStoreHandle {
    pub(super) fn diagnostics(&self) -> &crate::RuntimeDiagnosticsRecorder {
        &self.diagnostics
    }

    pub fn new(
        shared: LocalStoreHandle,
        diagnostics: std::sync::Arc<facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
    ) -> Self {
        Self {
            shared,
            diagnostics,
        }
    }

    pub(super) fn background_store_handle_lock(
        &self,
    ) -> Result<BackgroundStoreGuard<'_>, RuntimeStoreAccessError> {
        self.shared
            .main_store_handle_lock_or_record_failure(&self.diagnostics)
            .map(|store| BackgroundStoreGuard {
                store,
                diagnostics: &self.diagnostics,
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(super) fn allocation_identity(&self) -> usize {
        Arc::as_ptr(&self.shared) as usize
    }
}

impl BackgroundStoreGuard<'_> {
    pub(super) fn diagnostics(&self) -> &crate::RuntimeDiagnosticsRecorder {
        self.diagnostics
    }

    fn record_step_failure(&self, step: crate::RuntimeDiagnosticErrorClass) {
        self.diagnostics.record_runtime_local_failure(
            step.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            step,
            false,
        );
    }

    fn recorded<T>(
        &self,
        step: crate::RuntimeDiagnosticErrorClass,
        result: Result<T, RuntimeStoreAccessError>,
    ) -> Result<T, RuntimeStoreAccessError> {
        result.inspect_err(|error: &RuntimeStoreAccessError| {
            self.diagnostics.record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                step,
                false,
            );
            self.diagnostics.record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                    error.diagnostic_class()
                },
                error.diagnostic_retryable(),
            );
        })
    }

    pub(super) fn persist_space_reminder_intents(
        &mut self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
        source_sequence: u64,
        source_accepted_epoch: u64,
        client_mutation_id: &str,
        intents: Vec<super::types::SpaceReminderIntent>,
    ) -> Result<(), RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = (|| {
            let grant = self.validated_space_grant_for_space(authority, space_id)?;
            if grant.accepted_epoch != source_accepted_epoch {
                self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_GRANT_EPOCH_MISMATCH);
                return Err(facets_store::StoreError::ClientMutationConflict.into());
            }
            let head = self
            .store
            .head_sequence(
                &facets_sync::ScopeId::for_space(space_id),
                &facets_store::space_operational_stream_id(space_id),
            ).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_HEAD_READ_FAILED); error })?
            .unwrap_or(0);
            if source_sequence > head {
                self.record_step_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_HEAD_UNCONFIRMED,
                );
                return Err(facets_store::StoreError::InvariantViolation(
                    facets_store::StoreInvariantFailure::UnconfirmedReminderProjection,
                )
                .into());
            }
            let mut stored = Vec::with_capacity(intents.len());
            for intent in intents {
                let intent_id = serde_json::to_string(&(
                    space_id.as_str(),
                    &intent.reminder_id,
                    &intent.schedule_generation,
                ))
                .inspect_err(|error| {
                    let cause = crate::JsonFailureSite::NotificationStoreIntentSerialization
                        .class(error.classify());
                    self.record_step_failure(cause);
                })
                .map_err(|_| {
                    facets_store::StoreError::Serialization(
                        facets_store::StoreSerializationFailure::ReminderIntentProjectionDecode,
                    )
                })?;
                stored.push(facets_store::NewBackgroundReminderIntent {
                    intent_id,
                    body: crate::AlertKind::of(&intent.reminder_id).0.group().one(),
                    reminder_id: intent.reminder_id,
                    space_id: space_id.clone(),
                    source_project_id: intent.source_project_id,
                    title: intent.title,
                    remind_at: intent.remind_at,
                    recurrence_json: intent.recurrence_json,
                    schedule_generation: intent.schedule_generation,
                    intent_generation: source_sequence.to_string(),
                    grant_epoch: grant.grant_epoch,
                });
            }
            facets_store::validate_required_client_mutation_id(client_mutation_id)
                .and_then(|client_mutation_id| {
                    self.store.replace_space_reminder_intents(
                        space_id,
                        source_sequence,
                        source_accepted_epoch,
                        &client_mutation_id,
                        stored,
                    )
                })
                .map_err(|error| {
                    self.record_step_failure(
                        crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_WRITE_FAILED,
                    );
                    error
                })?;
            Ok(())
        })();
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_PERSIST_SPACE_REMINDER_INTENTS,
            result,
        )
    }

    pub(super) fn current_background_reminder_time(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<(String, bool)>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .current_background_reminder_time(notification_id)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_REMINDER_INTENT_IS_CURRENT,
            result,
        )
    }

    pub(super) fn list_all_background_reminder_intents(
        &mut self,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .list_all_background_reminder_intents()
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_BACKGROUND_REMINDER_INTENTS, result)
    }

    pub(super) fn list_reminder_space_names(
        &mut self,
    ) -> Result<std::collections::BTreeMap<facets_sync::SpaceId, String>, RuntimeStoreAccessError>
    {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .list_visible_host_space_structure_records()
            .map(|spaces| {
                spaces
                    .into_iter()
                    .map(|space| (space.space_id, space.display_name))
                    .collect()
            })
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_REMINDER_SPACE_NAMES,
            result,
        )
    }

    pub(super) fn list_all_reminder_schedule_registrations(
        &mut self,
    ) -> Result<Vec<StoredReminderScheduleRegistration>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .list_all_reminder_schedule_registrations()
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_REMINDER_SCHEDULE_REGISTRATIONS, result)
    }

    pub(super) fn schedule_background_reminder_occurrence(
        &mut self,
        registration: NewReminderScheduleRegistration,
    ) -> Result<StoredReminderScheduleRegistration, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .schedule_background_reminder_occurrence(registration)
            .map_err(Into::into);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_SCHEDULE_BACKGROUND_REMINDER_OCCURRENCE, result)
    }

    pub(super) fn upsert_background_notification_record(
        &mut self,
        notification: NewBackgroundNotificationRecord,
    ) -> Result<StoredBackgroundNotificationRecord, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .upsert_background_notification_record(notification)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD, result)
    }

    pub(super) fn upsert_background_notification_record_with_account_notification(
        &mut self,
        notification: NewBackgroundNotificationRecord,
        account_notification: AccountNotification,
    ) -> Result<StoredBackgroundNotificationRecord, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .upsert_background_notification_record_with_account_notification(
                notification,
                account_notification,
            )
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD_WITH_ACCOUNT_NOTIFICATION, result)
    }

    pub(super) fn insert_account_notification(
        &mut self,
        account_notification: AccountNotification,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .insert_account_notification(account_notification)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INSERT_ACCOUNT_NOTIFICATION,
            result,
        )
    }

    pub(super) fn mark_account_notification_read_if_present(
        &mut self,
        notification_id: &str,
        read_at: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        let result = match self
            .store
            .mark_account_notification_read(notification_id, read_at)
        {
            Err(facets_store::StoreError::Validation(
                facets_store::StoreValidationFailure::ShellNotificationNotFound,
            )) => Ok(()),
            other => other.map_err(RuntimeStoreAccessError::from),
        };
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_MARK_ACCOUNT_NOTIFICATION_READ,
            result,
        )
    }

    pub(super) fn load_background_notification_record(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredBackgroundNotificationRecord>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .load_background_notification_record(notification_id)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LOAD_BACKGROUND_NOTIFICATION_RECORD, result)
    }

    pub(super) fn load_reminder_schedule_registration_by_notification(
        &mut self,
        notification_id: &str,
    ) -> Result<Option<StoredReminderScheduleRegistration>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .load_reminder_schedule_registration_by_notification(notification_id)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LOAD_REMINDER_SCHEDULE_REGISTRATION_BY_NOTIFICATION, result)
    }

    pub(super) fn list_all_background_notification_records(
        &mut self,
    ) -> Result<Vec<StoredBackgroundNotificationRecord>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .list_all_background_notification_records()
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_BACKGROUND_NOTIFICATION_RECORDS, result)
    }

    pub(super) fn upsert_background_cleanup_marker(
        &mut self,
        marker: NewBackgroundCleanupMarker,
    ) -> Result<StoredBackgroundCleanupMarker, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .upsert_background_cleanup_marker(marker)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_CLEANUP_MARKER,
            result,
        )
    }

    pub(super) fn list_background_cleanup_markers(
        &mut self,
    ) -> Result<Vec<StoredBackgroundCleanupMarker>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .list_background_cleanup_markers()
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_BACKGROUND_CLEANUP_MARKERS,
            result,
        )
    }

    pub(super) fn delete_background_cleanup_marker(
        &mut self,
        marker_id: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = self
            .store
            .delete_background_cleanup_marker(marker_id)
            .map_err(RuntimeStoreAccessError::from);
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_DELETE_BACKGROUND_CLEANUP_MARKER,
            result,
        )
    }

    pub(super) fn available_space_grant_for_space(
        &mut self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = match self
            .validated_space_grant_for_space(authority, space_id)
        {
            Ok(grant) => Ok(Some(grant)),
            Err(RuntimeStoreAccessError::SyncGateFailed {
                reason:
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::DeviceRetired(_)),
                ..
            }) => Ok(None),
            Err(error @ RuntimeStoreAccessError::Store(_))
            | Err(error @ RuntimeStoreAccessError::LocalStoreNotOpen { .. })
            | Err(
                error @ RuntimeStoreAccessError::SyncGateFailed {
                    reason:
                        crate::SyncGateRefusal::StoreFailure(_)
                        | crate::SyncGateRefusal::StoreFailed(_)
                        | crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::StoreUnavailable
                            | crate::SecurityFailureCode::InvalidSyncAuthority,
                        ),
                    ..
                },
            ) => Err(error),
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPTIONAL_GRANT;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                self.diagnostics
                    .record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                        &diagnostic_discard_error,
                    ) },
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                Ok(None)
            }
        };
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_AVAILABLE_SPACE_GRANT_FOR_SPACE,
            result,
        )
    }

    pub(super) fn validated_space_grant_for_space(
        &mut self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        let result: Result<_, RuntimeStoreAccessError> = (|| {
            let state = authority.runtime_state();
            let (binding, current_device_binding_id) =
            authority
                .binding_and_device()
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                }).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_ACCOUNT_BINDING_MISSING); error })?;
            if let Some(retirement) = self
                .store
                .device_retirement_in_effect()
                .map_err(RuntimeStoreAccessError::from).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_READ_FAILED); error })?
            {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::DeviceRetired(retirement),
                    ),
                });
            }
            let stored_authority = self
            .store
            .load_space_authority_record(space_id)
            .map_err(RuntimeStoreAccessError::from).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_READ_FAILED); error })?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            }).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_MISSING); error })?;
            if stored_authority.space_id != *space_id {
                self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_SPACE_MISMATCH);
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                });
            }
            let stored_grant = self
            .store
            .load_space_grant_record(
                &binding.vault_id,
                &stored_authority.sync_scope_id,
                &stored_authority.sync_stream_id,
            )
            .map_err(RuntimeStoreAccessError::from).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_RECORD_READ_FAILED); error })?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            }).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_RECORD_MISSING); error })?;
            let grant = authority.grant_from_stored(stored_grant).map_err(|error| {
                self.record_step_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_PROVIDER_REFUSED,
                );
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: error.into(),
                }
            })?;
            if grant.space_id != *space_id
                || grant.scope_id != stored_authority.sync_scope_id
                || grant.stream_id != stored_authority.sync_stream_id
            {
                self.record_step_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_TUPLE_MISMATCH,
                );
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                });
            }
            authority
            .validate_grant(
                &mut **self.store,
                binding,
                current_device_binding_id,
                &grant,
            )
            .inspect_err(|reason| {
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_VALIDATION_REFUSED.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::sync_gate_source_cause_diagnostic_class(reason),
                    false,
                );
            })
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed { state, reason }).map_err(|error| { self.record_step_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_VALIDATION_REFUSED); error })?;
            Ok(grant)
        })();
        self.recorded(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_VALIDATED_SPACE_GRANT_FOR_SPACE,
            result,
        )
    }
}
