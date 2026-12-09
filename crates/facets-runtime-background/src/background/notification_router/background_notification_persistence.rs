use facets_store::{
    BackgroundNotificationState, NewBackgroundNotificationRecord,
    ReminderScheduleRegistrationState, StoredBackgroundNotificationRecord,
    StoredReminderScheduleRegistration,
};

use crate::runtime_foundation::command_status::LocalRuntimeState;

use super::super::{
    authority::BackgroundWorkspaceAuthority, kernel::BackgroundKernel, store::BackgroundStoreGuard,
    BackgroundDenial,
};

pub(super) fn load_background_notification_context(
    kernel: &BackgroundKernel,
    notification_id: &str,
) -> Result<
    (
        StoredBackgroundNotificationRecord,
        Option<StoredReminderScheduleRegistration>,
    ),
    BackgroundDenial,
> {
    let mut store = kernel
        .store
        .background_store_handle_lock()
        .map_err(|error| {
            let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_LOCK;
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                step,
                false,
            );
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
            BackgroundDenial::Unavailable
        })?;
    let existing = store
        .load_background_notification_record(notification_id)
        .map_err(|error| {
            let step = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_RECORD_READ;
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                step,
                false,
            );
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
            BackgroundDenial::Unavailable
        })?
        .ok_or_else(|| {
            kernel.store.diagnostics().record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CONTEXT_LOAD_RECORD_MISSING
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CONTEXT_LOAD_RECORD_MISSING,
                false,
            );
            BackgroundDenial::Unavailable
        })?;
    let registration = store
        .load_reminder_schedule_registration_by_notification(notification_id)
        .map_err(|error| {
            let step =
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_REGISTRATION_READ;
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                step,
                false,
            );
            kernel.store.diagnostics().record_runtime_local_failure(
                step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
            BackgroundDenial::Unavailable
        })?;
    Ok((existing, registration))
}

pub(super) fn notification_context_snapshot_matches(
    snapshot_notification: &StoredBackgroundNotificationRecord,
    snapshot_registration: Option<&StoredReminderScheduleRegistration>,
    current_notification: &StoredBackgroundNotificationRecord,
    current_registration: Option<&StoredReminderScheduleRegistration>,
) -> bool {
    snapshot_notification == current_notification && snapshot_registration == current_registration
}

pub(super) fn cancelled_notification_from_existing(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    notification: StoredBackgroundNotificationRecord,
) -> Result<Option<NewBackgroundNotificationRecord>, BackgroundDenial> {
    if notification.notification_state != BackgroundNotificationState::Pending {
        return Ok(None);
    }
    Ok(Some(NewBackgroundNotificationRecord {
        notification_id: notification.notification_id,
        reminder_id: notification.reminder_id,
        space_id: notification.space_id,
        source_project_id: notification.source_project_id,
        route_path: notification.route_path,
        notification_state: BackgroundNotificationState::Cancelled,
        delivered_at: notification.delivered_at,
        dismissed_at: None,
        clicked_at: None,
        cancelled_at: Some(
            facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| {let cause=match error{facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_NOT_POSITIVE,};diagnostics.record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false);BackgroundDenial::Unavailable})?
                .to_string(),
        ),
    }))
}

pub(super) fn notification_state_is_terminal(state: BackgroundNotificationState) -> bool {
    matches!(
        state,
        BackgroundNotificationState::Dismissed
            | BackgroundNotificationState::Clicked
            | BackgroundNotificationState::Cancelled
    )
}

pub(super) fn registration_state_is_terminal(state: ReminderScheduleRegistrationState) -> bool {
    matches!(
        state,
        ReminderScheduleRegistrationState::Dismissed
            | ReminderScheduleRegistrationState::Clicked
            | ReminderScheduleRegistrationState::Cancelled
    )
}

pub(super) fn notification_route_path(
    notification: &StoredBackgroundNotificationRecord,
    registration: Option<&StoredReminderScheduleRegistration>,
) -> Option<String> {
    notification
        .route_path
        .clone()
        .or_else(|| {
            registration.map(|registration| {
                route_path_from_target(
                    &registration.space_id,
                    registration.source_project_id.as_deref(),
                )
            })
        })
        .or_else(|| {
            notification.space_id.as_deref().map(|space_id| {
                route_path_from_target(
                    &facets_sync::SpaceId::from(space_id),
                    notification.source_project_id.as_deref(),
                )
            })
        })
}

fn route_path_from_target(
    space_id: &facets_sync::SpaceId,
    source_project_id: Option<&str>,
) -> String {
    match source_project_id {
        Some(source_project_id) => format!("/spaces/{space_id}/projects/{source_project_id}"),
        None => format!("/spaces/{space_id}/overview"),
    }
}

pub(super) fn validate_notification_authority(
    store: &mut BackgroundStoreGuard<'_>,
    authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    space_id: Option<&facets_sync::SpaceId>,
    grant_epoch: Option<u64>,
) -> Result<(), BackgroundDenial> {
    if !notification_runtime_authority_live(store.diagnostics(), authority) {
        store.diagnostics().record_runtime_local_failure(
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_NOT_LIVE.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_NOT_LIVE,
            false,
        );
        return Err(background_denial_for_current_state(
            store.diagnostics(),
            authority,
        ));
    }
    match space_id {
        Some(space_id) => {
            let persisted_grant = store
                .validated_space_grant_for_space(authority, space_id)
                .map_err(|error| { store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_VALIDATION_REFUSED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_VALIDATION_REFUSED,false);store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_VALIDATION_REFUSED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,error.diagnostic_class(),false); background_denial_for_current_state(store.diagnostics(), authority) })?;
            if grant_epoch.is_none_or(|epoch| persisted_grant.grant_epoch == epoch) {
                Ok(())
            } else {
                Err({
                    store.diagnostics().record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_EPOCH_MISMATCH.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_EPOCH_MISMATCH,false);
                    background_denial_for_current_state(store.diagnostics(), authority)
                })
            }
        }
        None => Ok(()),
    }
}

pub(super) fn validate_delivery_authority_for_presentation(
    store: &mut BackgroundStoreGuard<'_>,
    authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    space_id: Option<&facets_sync::SpaceId>,
    grant_epoch: Option<u64>,
    presentation: crate::BackgroundNotificationPresentation,
) -> Result<(), BackgroundDenial> {
    let validation = validate_notification_authority(store, authority, space_id, grant_epoch);
    if validation.is_ok() {
        return Ok(());
    }
    if presentation == crate::BackgroundNotificationPresentation::LockedMetadata
        && authority.runtime_state() == LocalRuntimeState::Locked
    {
        Ok(())
    } else {
        validation
    }
}

pub(super) fn background_denial_for_current_state(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
) -> BackgroundDenial {
    match authority.runtime_state() {
        LocalRuntimeState::Locked => BackgroundDenial::Locked,
        _ if authority.provider_context().inspect_err(|error| {diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_POLICY_PROVIDER_FAILED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_POLICY_PROVIDER_FAILED,false);diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_POLICY_PROVIDER_FAILED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,error.security_failure_diagnostic_class(),false);}).is_err() => BackgroundDenial::ProviderUnavailable,
        _ => BackgroundDenial::Unavailable,
    }
}

fn notification_runtime_authority_live(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
) -> bool {
    match authority.runtime_state() {
        LocalRuntimeState::Locked => {
            diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_LOCKED.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_LOCKED,
                false,
            );
            return false;
        }
        LocalRuntimeState::Error => {
            diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_ERROR.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_ERROR,
                false,
            );
            return false;
        }
        _ => {}
    }
    authority.provider_context().inspect_err(|error| { diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_PROVIDER_FAILED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_PROVIDER_FAILED,false);diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_PROVIDER_FAILED.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,error.security_failure_diagnostic_class(),false); }).is_ok() && authority.binding_and_device().or_else(|| {diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_BINDING_OR_DEVICE_MISSING.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_BINDING_OR_DEVICE_MISSING,false);None}).is_some()
}
