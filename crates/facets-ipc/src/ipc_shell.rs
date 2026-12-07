use facets_runtime::{
    CaptureDraft, CaptureResolutionWarning, CaptureScope, DismissShellQuickThoughtRequest,
    FacetsRuntime, MarkShellNotificationReadRequest, RecordCaptureSpaceRequest,
    ResolveCaptureRequest, ResolvedCapture, SpaceScopedParsedCapture, SubmitCaptureRequest,
};
use facets_store::StoreError;
use serde::{Deserialize, Serialize};

use crate::{
    CaptureEditableDraftDto, CaptureEditableKindDto, CaptureEventScheduleDto,
    CaptureResolvableDraftDto, CaptureResolveRequestDto, CaptureResolveResponseDto,
    CaptureResolveStatusDto, CaptureResolveWarningDto, CaptureSubmitRequestDto,
    CaptureSubmitResponseDto, CaptureSubmitStatusDto, CaptureSurfaceScopeDto, CaptureTaskDueDto,
    OpaqueStoreErrorDto, RecordCaptureSpaceRequestDto, ResolvedCaptureDraftDto, ResolvedCaptureDto,
    SpaceRefusalReasonDto,
};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum LegalPageKindDto {
    Privacy,
    Terms,
    Refunds,
}

impl LegalPageKindDto {
    pub fn url(self) -> &'static str {
        match self {
            Self::Privacy => "https://getfacets.app/privacy",
            Self::Terms => "https://getfacets.app/terms",
            Self::Refunds => "https://getfacets.app/refunds",
        }
    }
}

#[derive(Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NotificationSoundSaveRequestDto {
    pub samples: Option<Vec<f32>>,
    pub sample_rate: u32,
}

#[derive(Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NotificationSoundDto {
    pub file_name: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryShellProfileRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ShellProfileDto {
    pub initials: String,
    pub name: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryShellProfileResponseDto {
    pub profile: ShellProfileDto,
    pub menu_label: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct MarkShellNotificationReadRequestDto {
    pub notification_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DismissShellQuickThoughtRequestDto {
    pub item_id: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ShellMutationStatusDto {
    Applied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ShellMutationResultDto {
    pub status: ShellMutationStatusDto,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub shell_state: Option<ShellStateMutationEnvelopeDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ShellStateMutationEnvelopeDto {
    pub shell_state_generation: u64,
    pub home_read_model: crate::home_read_model::QueryHomeReadModelResponseDto,
}

pub fn resolve_capture(
    runtime: &FacetsRuntime,
    request: CaptureResolveRequestDto,
) -> CaptureResolveResponseDto {
    let recurrence = match &request.draft {
        CaptureResolvableDraftDto::Task { recurrence, .. }
        | CaptureResolvableDraftDto::CalendarEvent { recurrence, .. }
        | CaptureResolvableDraftDto::Reminder { recurrence, .. } => recurrence.clone(),
    };
    match runtime
        .shared_surfaces()
        .resolve_capture(ResolveCaptureRequest {
            source_text: request.source_text,
            draft: request.draft.into(),
            now_iso: request.now_iso,
            timezone: request.timezone,
            scope: request.scope.into(),
        }) {
        Ok(resolved) => CaptureResolveResponseDto {
            status: CaptureResolveStatusDto::Resolved,
            capture: Some(ResolvedCaptureDto {
                recurrence,
                ..resolved.into()
            }),
            unavailable_reason: None,
            diagnostic_reason: None,
        },
        Err(error) => CaptureResolveResponseDto {
            status: CaptureResolveStatusDto::Unavailable,
            capture: None,
            unavailable_reason: collapse_unavailable_reason(runtime, &error),
            diagnostic_reason: Some(diagnostic_unavailable_reason(&error)),
        },
    }
}

pub fn record_capture_space(
    runtime: &FacetsRuntime,
    request: RecordCaptureSpaceRequestDto,
) -> ShellMutationResultDto {
    match runtime
        .shared_surfaces()
        .record_capture_into_space(RecordCaptureSpaceRequest {
            space_id: request.space_id,
        }) {
        Ok(()) => applied_result(),
        Err(error) => unavailable_result(collapse_unavailable_reason(runtime, &error)),
    }
}

impl From<ResolvedCapture> for ResolvedCaptureDto {
    fn from(resolved: ResolvedCapture) -> Self {
        let draft = match resolved.parsed {
            SpaceScopedParsedCapture::Task {
                title,
                due,
                priority,
            } => ResolvedCaptureDraftDto::Task {
                title,
                due: due.map(CaptureTaskDueDto::from),
                priority,
            },
            SpaceScopedParsedCapture::Event {
                title,
                schedule,
                location,
            } => ResolvedCaptureDraftDto::CalendarEvent {
                title,
                schedule: schedule.into(),
                timezone: resolved.timezone.clone(),
                location,
            },
            SpaceScopedParsedCapture::Reminder {
                title,
                remind_at,
                location,
            } => ResolvedCaptureDraftDto::Reminder {
                title,
                remind_at,
                location,
            },
        };
        Self {
            recurrence: None,
            space_id: resolved.space_id,
            source_project_id: resolved.source_project_id,
            draft,
            warnings: resolved
                .warnings
                .into_iter()
                .map(|warning| match warning {
                    CaptureResolutionWarning::DateNotUnderstood => {
                        CaptureResolveWarningDto::DateNotUnderstood
                    }
                    CaptureResolutionWarning::SavedAsTask => CaptureResolveWarningDto::SavedAsTask,
                    CaptureResolutionWarning::EndTimeNotUnderstood => {
                        CaptureResolveWarningDto::EndTimeNotUnderstood
                    }
                })
                .collect(),
        }
    }
}

pub fn query_shell_profile(
    runtime: &FacetsRuntime,
    _request: QueryShellProfileRequestDto,
) -> Result<QueryShellProfileResponseDto, OpaqueStoreErrorDto> {
    try_query_shell_profile(runtime)
        .map_err(|error| crate::error_from_runtime_store(runtime, error))
}

pub(crate) fn try_query_shell_profile(
    runtime: &FacetsRuntime,
) -> Result<QueryShellProfileResponseDto, facets_runtime::RuntimeStoreAccessError> {
    let profile = runtime.shared_surfaces().query_shell_profile()?;
    Ok(QueryShellProfileResponseDto {
        profile: ShellProfileDto {
            initials: profile.initials,
            name: profile.name,
        },
        menu_label: profile.menu_label,
    })
}

pub fn mark_shell_notification_read(
    runtime: &FacetsRuntime,
    request: MarkShellNotificationReadRequestDto,
) -> ShellMutationResultDto {
    match runtime
        .shared_surfaces()
        .mark_shell_notification_read(MarkShellNotificationReadRequest {
            notification_id: request.notification_id,
        }) {
        Ok(()) => applied_result(),
        Err(error) => unavailable_result(collapse_unavailable_reason(runtime, &error)),
    }
}

pub fn dismiss_shell_quick_thought(
    runtime: &FacetsRuntime,
    request: DismissShellQuickThoughtRequestDto,
) -> ShellMutationResultDto {
    match runtime
        .shared_surfaces()
        .dismiss_shell_quick_thought(DismissShellQuickThoughtRequest {
            item_id: request.item_id,
            client_mutation_id: request.client_mutation_id,
        }) {
        Ok(result) => applied_result_with_shell_state(runtime, result.shell_state),
        Err(error) => unavailable_result(collapse_unavailable_reason(runtime, &error)),
    }
}

pub fn submit_capture(
    runtime: &FacetsRuntime,
    request: CaptureSubmitRequestDto,
) -> CaptureSubmitResponseDto {
    submit_capture_with_authority(runtime, request, None)
}

pub fn submit_capture_for_local_bridge(
    runtime: &FacetsRuntime,
    request: CaptureSubmitRequestDto,
    expected_authority_fingerprint: &str,
) -> CaptureSubmitResponseDto {
    submit_capture_with_authority(runtime, request, Some(expected_authority_fingerprint))
}

fn submit_capture_with_authority(
    runtime: &FacetsRuntime,
    request: CaptureSubmitRequestDto,
    expected_authority_fingerprint: Option<&str>,
) -> CaptureSubmitResponseDto {
    let dispatch_authority = match expected_authority_fingerprint {
        Some(expected) => match runtime
            .runtime_authority()
            .pin_local_bridge_dispatch_authority(expected)
        {
            Ok(guard) => Some(guard),
            Err(report) => {
                return CaptureSubmitResponseDto {
                    status: CaptureSubmitStatusDto::Unavailable,
                    kind: None,
                    message: "Capture could not be saved.".to_string(),
                    unavailable_reason: collapse_local_bridge_reservation_reason(report.reason),
                    shell_state: None,
                    diagnostic_reason: report.reason.map(|reason| reason.as_str().to_string()),
                }
            }
        },
        None => None,
    };
    let apply = || match request.draft {
        CaptureEditableDraftDto::Thought { .. } => submit_thought_capture(runtime, request),
        _ => submit_operational_capture(runtime, request),
    };
    match dispatch_authority {
        Some(authority) => authority.with_current_authority(apply),
        None => apply(),
    }
}

fn submit_operational_capture(
    runtime: &FacetsRuntime,
    request: CaptureSubmitRequestDto,
) -> CaptureSubmitResponseDto {
    let recurrence = match &request.draft {
        CaptureEditableDraftDto::Task { recurrence, .. }
        | CaptureEditableDraftDto::CalendarEvent { recurrence, .. }
        | CaptureEditableDraftDto::Reminder { recurrence, .. } => recurrence.as_ref(),
        CaptureEditableDraftDto::Thought { .. } => None,
    };
    let Ok(recurrence_json) = recurrence.map(serde_json::to_string).transpose() else {
        return capture_unavailable_response(
            "Capture could not be saved.",
            SpaceRefusalReasonDto::Unavailable,
        );
    };
    let resolved = match runtime
        .shared_surfaces()
        .resolve_capture(ResolveCaptureRequest {
            source_text: request.source_text,
            draft: request.draft.into(),
            now_iso: request.now_iso,
            timezone: request.timezone,
            scope: request.scope.into(),
        }) {
        Ok(resolved) => resolved,
        Err(error) => {
            return CaptureSubmitResponseDto {
                status: CaptureSubmitStatusDto::Unavailable,
                kind: None,
                message: "Capture could not be saved.".to_string(),
                unavailable_reason: collapse_unavailable_reason(runtime, &error),
                shell_state: None,
                diagnostic_reason: Some(diagnostic_unavailable_reason(&error)),
            }
        }
    };
    let Ok(assignee_ids) = crate::shared_surfaces::assignee_accounts(
        runtime,
        &resolved.space_id,
        &request.assignee_member_ids,
    ) else {
        return capture_unavailable_response(
            "That person isn't in this Space anymore. Pick someone else.",
            SpaceRefusalReasonDto::Unavailable,
        );
    };
    let mutation =
        resolved.operational_mutation(recurrence_json, &request.client_mutation_id, assignee_ids);
    let applied = crate::shared_surfaces::apply_operational_mutation_to_space(
        runtime,
        resolved.space_id.clone(),
        &request.client_mutation_id,
        None,
        &mutation,
    );
    if !applied.status.applied() {
        return CaptureSubmitResponseDto {
            status: CaptureSubmitStatusDto::Unavailable,
            kind: None,
            message: "Capture could not be saved.".to_string(),
            unavailable_reason: applied.unavailable_reason,
            shell_state: None,
            diagnostic_reason: None,
        };
    }
    let default_space_refusal = runtime
        .shared_surfaces()
        .record_capture_into_space(RecordCaptureSpaceRequest {
            space_id: resolved.space_id.clone(),
        })
        .err()
        .map(|error| {
            collapse_unavailable_reason(runtime, &error)
                .unwrap_or(SpaceRefusalReasonDto::Unavailable)
        });
    let (kind, applied_message) = match resolved.parsed {
        SpaceScopedParsedCapture::Task { .. } => (CaptureEditableKindDto::Task, "Captured task."),
        SpaceScopedParsedCapture::Event { .. } => (
            CaptureEditableKindDto::CalendarEvent,
            "Captured calendar event.",
        ),
        SpaceScopedParsedCapture::Reminder { .. } => {
            (CaptureEditableKindDto::Reminder, "Captured reminder.")
        }
    };
    let message = std::iter::once(applied_message)
        .chain(resolved.warnings.iter().map(|warning| match warning {
            CaptureResolutionWarning::DateNotUnderstood => {
                "Couldn't work out the date, so it was saved without one."
            }
            CaptureResolutionWarning::SavedAsTask => {
                "Couldn't work out the time, so it was saved as a task."
            }
            CaptureResolutionWarning::EndTimeNotUnderstood => {
                "Couldn't work out the end time, so it was left open."
            }
        }))
        .collect::<Vec<_>>()
        .join(" ");
    CaptureSubmitResponseDto {
        status: CaptureSubmitStatusDto::Applied,
        kind: Some(kind),
        message,
        unavailable_reason: default_space_refusal,
        shell_state: None,
        diagnostic_reason: None,
    }
}

fn submit_thought_capture(
    runtime: &FacetsRuntime,
    request: CaptureSubmitRequestDto,
) -> CaptureSubmitResponseDto {
    match runtime
        .shared_surfaces()
        .submit_capture(SubmitCaptureRequest {
            client_mutation_id: request.client_mutation_id,
            source_text: request.source_text,
            draft: request.draft.into(),
            now_iso: request.now_iso,
            timezone: request.timezone,
            locale: request.locale,
            scope: request.scope.into(),
        }) {
        Ok(result) => CaptureSubmitResponseDto {
            status: CaptureSubmitStatusDto::Applied,
            kind: CaptureEditableKindDto::from_wire(&result.kind),
            message: result.message,
            unavailable_reason: None,
            shell_state: match shell_state_to_dto(result.shell_state) {
                Ok(shell_state) => Some(shell_state),
                Err(error) => {
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            "local-bridge-dispatch",
                            facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_HOME_READ,
                            error.diagnostic,
                            false,
                        );
                    None
                }
            },
            diagnostic_reason: None,
        },
        Err(error) => CaptureSubmitResponseDto {
            status: CaptureSubmitStatusDto::Unavailable,
            kind: None,
            message: "Capture could not be saved.".to_string(),
            unavailable_reason: collapse_unavailable_reason(runtime, &error),
            shell_state: None,
            diagnostic_reason: Some(diagnostic_unavailable_reason(&error)),
        },
    }
}

fn capture_unavailable_response(
    message: &str,
    reason: SpaceRefusalReasonDto,
) -> CaptureSubmitResponseDto {
    CaptureSubmitResponseDto {
        status: CaptureSubmitStatusDto::Unavailable,
        kind: None,
        message: message.to_string(),
        unavailable_reason: Some(reason),
        shell_state: None,
        diagnostic_reason: None,
    }
}

pub fn capture_shell_surface_unavailable_response() -> CaptureSubmitResponseDto {
    capture_unavailable_response(
        "Capture could not be saved.",
        SpaceRefusalReasonDto::ShellSurfaceUnavailable,
    )
}

pub fn capture_apply_outcome_unknown_response() -> CaptureSubmitResponseDto {
    capture_unavailable_response(
        "Capture may have been saved, but the app did not confirm it.",
        SpaceRefusalReasonDto::CaptureApplyOutcomeUnknown,
    )
}

pub fn capture_apply_response_invalid_response() -> CaptureSubmitResponseDto {
    capture_unavailable_response(
        "Capture response was invalid.",
        SpaceRefusalReasonDto::CaptureApplyResponseInvalid,
    )
}

fn applied_result() -> ShellMutationResultDto {
    ShellMutationResultDto {
        status: ShellMutationStatusDto::Applied,
        unavailable_reason: None,
        shell_state: None,
    }
}

fn applied_result_with_shell_state(
    runtime: &FacetsRuntime,
    shell_state: facets_runtime::ShellStateSnapshot,
) -> ShellMutationResultDto {
    ShellMutationResultDto {
        status: ShellMutationStatusDto::Applied,
        unavailable_reason: None,
        shell_state: match shell_state_to_dto(shell_state) {
            Ok(shell_state) => Some(shell_state),
            Err(error) => {
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "local-bridge-dispatch",
                        facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_HOME_READ,
                        error.diagnostic,
                        false,
                    );
                None
            }
        },
    }
}

fn unavailable_result(reason: Option<SpaceRefusalReasonDto>) -> ShellMutationResultDto {
    ShellMutationResultDto {
        status: ShellMutationStatusDto::Unavailable,
        unavailable_reason: reason,
        shell_state: None,
    }
}

fn shell_state_to_dto(
    shell_state: facets_runtime::ShellStateSnapshot,
) -> Result<ShellStateMutationEnvelopeDto, OpaqueStoreErrorDto> {
    Ok(ShellStateMutationEnvelopeDto {
        shell_state_generation: shell_state.shell_state_generation,
        home_read_model: crate::home_read_model::conversions::query_home_read_model_response(
            shell_state.home,
        )?,
    })
}

fn collapse_unavailable_reason(
    runtime: &FacetsRuntime,
    error: &facets_runtime::RuntimeStoreAccessError,
) -> Option<SpaceRefusalReasonDto> {
    use facets_runtime::RuntimeStoreAccessError;
    use facets_store::StoreValidationFailure;
    match error {
        RuntimeStoreAccessError::Store(StoreError::Validation(
            StoreValidationFailure::CapturePriorityInvalid,
        )) => Some(SpaceRefusalReasonDto::CapturePriorityUnknown),
        RuntimeStoreAccessError::Store(StoreError::Validation(
            StoreValidationFailure::CaptureScheduleTextNotUnderstood,
        )) => Some(SpaceRefusalReasonDto::CaptureDateNotUnderstood),
        RuntimeStoreAccessError::SyncGateFailed {
            reason: facets_runtime::SyncGateRefusal::CaptureDefaultSpaceUnavailable,
            ..
        } => Some(SpaceRefusalReasonDto::CaptureSpaceRequired),
        RuntimeStoreAccessError::Store(
            StoreError::Validation(_) | StoreError::ProjectOutsideSpace,
        )
        | RuntimeStoreAccessError::SyncGateFailed {
            reason: facets_runtime::SyncGateRefusal::CaptureThoughtIsNotSpaceScoped,
            ..
        } => None,
        RuntimeStoreAccessError::LocalStoreNotOpen { .. }
        | RuntimeStoreAccessError::SyncGateFailed { .. }
        | RuntimeStoreAccessError::Store(_) => {
            let reason = crate::errors::space_authority_refusal(runtime, error).reason();
            (reason != SpaceRefusalReasonDto::Unavailable).then_some(reason)
        }
    }
}

pub(crate) fn collapse_local_bridge_reservation_reason(
    reason: Option<facets_runtime::RuntimeDiagnosticErrorClass>,
) -> Option<SpaceRefusalReasonDto> {
    if reason == Some(facets_runtime::RuntimeDiagnosticErrorClass::RUNTIME_BUSY) {
        Some(SpaceRefusalReasonDto::AuthorityTransitionInProgress)
    } else if reason == Some(facets_runtime::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE) {
        Some(SpaceRefusalReasonDto::CliGrantStale)
    } else {
        None
    }
}

fn diagnostic_unavailable_reason(error: &facets_runtime::RuntimeStoreAccessError) -> String {
    error.reason().to_string()
}

impl From<CaptureSurfaceScopeDto> for CaptureScope {
    fn from(value: CaptureSurfaceScopeDto) -> Self {
        match value {
            CaptureSurfaceScopeDto::Home { .. } => CaptureScope::DefaultSpace,
            CaptureSurfaceScopeDto::Space { space_id, .. } => CaptureScope::Space { space_id },
            CaptureSurfaceScopeDto::Project {
                space_id,
                project_id,
                ..
            } => CaptureScope::Project {
                space_id,
                project_id,
            },
        }
    }
}

impl From<CaptureEditableDraftDto> for CaptureDraft {
    fn from(value: CaptureEditableDraftDto) -> Self {
        match value {
            CaptureEditableDraftDto::Task {
                recurrence: _,
                title,
                due,
                due_date_text,
                due_time_text,
                priority,
            } => {
                let (due_at, due_date) = match due {
                    Some(CaptureTaskDueDto::At { at }) => (Some(at), None),
                    Some(CaptureTaskDueDto::Date { date }) => (None, Some(date)),
                    None => (None, None),
                };
                CaptureDraft::Task {
                    title,
                    due_at,
                    due_date,
                    due_date_text,
                    due_time_text,
                    priority: priority.map(|value| value.as_str().to_string()),
                }
            }
            CaptureEditableDraftDto::CalendarEvent {
                recurrence: _,
                title,
                schedule,
                date_text,
                time_text,
                end_time_text,
                duration_minutes,
                location,
            } => {
                let (start_at, end_at, start_date, end_date) = match schedule {
                    Some(CaptureEventScheduleDto::At { start_at, end_at }) => {
                        (Some(start_at), end_at, None, None)
                    }
                    Some(CaptureEventScheduleDto::Date {
                        start_date,
                        end_date,
                    }) => (None, None, Some(start_date), Some(end_date)),
                    None => (None, None, None, None),
                };
                CaptureDraft::Event {
                    title,
                    start_at,
                    end_at,
                    start_date,
                    end_date,
                    date_text,
                    time_text,
                    end_time_text,
                    duration_minutes,
                    location,
                }
            }
            CaptureEditableDraftDto::Reminder {
                recurrence: _,
                title,
                remind_at,
                remind_at_text,
                location,
            } => CaptureDraft::Reminder {
                title,
                remind_at,
                remind_at_text,
                location,
            },
            CaptureEditableDraftDto::Thought { text } => CaptureDraft::Thought { text },
        }
    }
}

impl From<CaptureResolvableDraftDto> for CaptureEditableDraftDto {
    fn from(value: CaptureResolvableDraftDto) -> Self {
        match value {
            CaptureResolvableDraftDto::Task {
                title,
                recurrence,
                due,
                due_date_text,
                due_time_text,
                priority,
            } => CaptureEditableDraftDto::Task {
                title,
                recurrence,
                due,
                due_date_text,
                due_time_text,
                priority,
            },
            CaptureResolvableDraftDto::CalendarEvent {
                title,
                recurrence,
                schedule,
                date_text,
                time_text,
                end_time_text,
                duration_minutes,
                location,
            } => CaptureEditableDraftDto::CalendarEvent {
                title,
                recurrence,
                schedule,
                date_text,
                time_text,
                end_time_text,
                duration_minutes,
                location,
            },
            CaptureResolvableDraftDto::Reminder {
                title,
                recurrence,
                remind_at,
                remind_at_text,
                location,
            } => CaptureEditableDraftDto::Reminder {
                title,
                recurrence,
                remind_at,
                remind_at_text,
                location,
            },
        }
    }
}

impl From<CaptureResolvableDraftDto> for CaptureDraft {
    fn from(value: CaptureResolvableDraftDto) -> Self {
        CaptureEditableDraftDto::from(value).into()
    }
}

#[cfg(test)]
mod tests {
    use super::ShellMutationStatusDto;

    #[test]
    fn shell_mutation_status_keeps_every_closed_wire_value() {
        let cases = [
            (ShellMutationStatusDto::Applied, "applied"),
            (ShellMutationStatusDto::Unavailable, "unavailable"),
        ];

        for (status, expected) in cases {
            assert_eq!(serde_json::to_value(status).unwrap(), expected);
        }
    }
}
