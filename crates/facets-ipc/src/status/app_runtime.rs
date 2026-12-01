use std::sync::atomic::{AtomicU64, Ordering};

use facets_runtime::FacetsRuntime;
use serde::Serialize;

use crate::{
    query_home_read_model, query_spaces_read_model, QueryHomeReadModelRequestDto,
    QueryHomeReadModelResponseDto, QueryShellProfileResponseDto, QuerySpacesReadModelResponseDto,
};

static APP_RUNTIME_GENERATION: AtomicU64 = AtomicU64::new(1);

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AppRuntimeSurfaceDto {
    Documents,
    Home,
    Profile,
    Runtime,
    Spaces,
    Workspace,
    Files,
    AccountSettings,
}

impl AppRuntimeSurfaceDto {
    fn is_in_app_runtime_snapshot(&self) -> bool {
        !matches!(self, Self::Documents | Self::AccountSettings)
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AppRuntimeDegradedSurfaceDto {
    pub surface: AppRuntimeSurfaceDto,
    pub unavailable_reason: AppRuntimeUnavailableReasonDto,
    pub retryable: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AppRuntimeUnavailableReasonDto {
    AccountMismatch,
    DeviceMismatch,
    GrantMissing,
    GrantRevoked,
    Locked,
    PortableRecoveryRequired,
    ProviderUnavailable,
    WorkspaceUnavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AppRuntimeSurfaceSnapshotDto {
    pub home: Option<QueryHomeReadModelResponseDto>,
    pub profile: Option<QueryShellProfileResponseDto>,
    pub spaces: Option<QuerySpacesReadModelResponseDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AppRuntimeSnapshotDto {
    pub generation: u64,
    pub profile: Option<QueryShellProfileResponseDto>,
    pub spaces: Option<QuerySpacesReadModelResponseDto>,
    pub home: Option<QueryHomeReadModelResponseDto>,
    pub degraded_surfaces: Vec<AppRuntimeDegradedSurfaceDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AppRuntimeUpdatedEventDto {
    pub generation: u64,
    pub invalidated: Vec<AppRuntimeSurfaceDto>,
    pub surfaces: Option<AppRuntimeSurfaceSnapshotDto>,
    pub retracted_space_ids: Vec<facets_sync::SpaceId>,
}

pub(crate) fn next_app_runtime_generation() -> u64 {
    APP_RUNTIME_GENERATION.fetch_add(1, Ordering::AcqRel) + 1
}

pub fn app_runtime_updated_event(
    invalidated: Vec<AppRuntimeSurfaceDto>,
    surfaces: Option<AppRuntimeSurfaceSnapshotDto>,
    read_generation: u64,
    retracted_space_ids: Vec<facets_sync::SpaceId>,
) -> AppRuntimeUpdatedEventDto {
    let generation = if retracted_space_ids.is_empty()
        && !invalidated
            .iter()
            .any(AppRuntimeSurfaceDto::is_in_app_runtime_snapshot)
    {
        current_app_runtime_generation()
    } else {
        next_app_runtime_generation()
    };
    let surfaces = if generation == read_generation + 1 {
        surfaces
    } else {
        None
    };
    AppRuntimeUpdatedEventDto {
        generation,
        invalidated,
        surfaces,
        retracted_space_ids,
    }
}

pub fn query_app_runtime_surface_patch(
    runtime: &FacetsRuntime,
    invalidated: &[AppRuntimeSurfaceDto],
) -> Option<AppRuntimeSurfaceSnapshotDto> {
    if !invalidated
        .iter()
        .any(AppRuntimeSurfaceDto::is_in_app_runtime_snapshot)
        || invalidated.iter().any(|surface| {
            matches!(
                surface,
                AppRuntimeSurfaceDto::Runtime | AppRuntimeSurfaceDto::Workspace
            )
        })
    {
        return None;
    }
    let mut patch = AppRuntimeSurfaceSnapshotDto {
        home: None,
        profile: None,
        spaces: None,
    };
    if invalidated.contains(&AppRuntimeSurfaceDto::Spaces) {
        patch.spaces = Some(match query_spaces_read_model(runtime) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                runtime.record_app_runtime_surface_failure(
                    facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ,
                    error.diagnostic,
                    is_retryable_read_failure(error.diagnostic),
                );
                return None;
            }
        });
    }
    if invalidated.contains(&AppRuntimeSurfaceDto::Home)
        || invalidated.contains(&AppRuntimeSurfaceDto::Profile)
    {
        if invalidated.contains(&AppRuntimeSurfaceDto::Home) {
            patch.home = Some(
                match query_home_read_model(runtime, QueryHomeReadModelRequestDto {}) {
                    Ok(snapshot) => snapshot,
                    Err(error) => {
                        runtime.record_app_runtime_surface_failure(
                            facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_HOME_READ,
                            error.diagnostic,
                            is_retryable_read_failure(error.diagnostic),
                        );
                        return None;
                    }
                },
            );
        }
        if invalidated.contains(&AppRuntimeSurfaceDto::Profile) {
            patch.profile = Some(match crate::shell::try_query_shell_profile(runtime) {
                Ok(profile) => profile,
                Err(error) => {
                    runtime.record_app_runtime_surface_failure(
                        facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_PROFILE_READ,
                        error.diagnostic_class(),
                        error.diagnostic_retryable(),
                    );
                    return None;
                }
            });
        }
    }
    Some(patch)
}

pub fn query_app_runtime_snapshot(runtime: &FacetsRuntime) -> AppRuntimeSnapshotDto {
    let generation = current_app_runtime_generation();
    let mut degraded_surfaces = Vec::new();
    let spaces = match query_spaces_read_model(runtime) {
        Ok(snapshot) => Some(snapshot),
        Err(error) => {
            degraded_surfaces.push(degraded_surface(
                runtime,
                AppRuntimeSurfaceDto::Spaces,
                error.diagnostic,
            ));
            None
        }
    };

    let profile = match crate::shell::try_query_shell_profile(runtime) {
        Ok(profile) => Some(profile),
        Err(error) => {
            degraded_surfaces.push(degraded_surface(
                runtime,
                AppRuntimeSurfaceDto::Profile,
                error.diagnostic_class(),
            ));
            None
        }
    };

    let home = match query_home_read_model(runtime, QueryHomeReadModelRequestDto {}) {
        Ok(snapshot) => Some(snapshot),
        Err(error) => {
            degraded_surfaces.push(degraded_surface(
                runtime,
                AppRuntimeSurfaceDto::Home,
                error.diagnostic,
            ));
            None
        }
    };

    AppRuntimeSnapshotDto {
        generation,
        profile,
        spaces,
        home,
        degraded_surfaces,
    }
}

pub fn current_app_runtime_generation() -> u64 {
    APP_RUNTIME_GENERATION.load(Ordering::Acquire)
}

fn degraded_surface(
    runtime: &FacetsRuntime,
    surface: AppRuntimeSurfaceDto,
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> AppRuntimeDegradedSurfaceDto {
    let unavailable_reason = collapse_unavailable_reason(reason);
    if unavailable_reason == AppRuntimeUnavailableReasonDto::ProviderUnavailable {
        runtime.record_app_runtime_surface_failure(
            surface_read_diagnostic_stage(&surface),
            reason,
            is_retryable_read_failure(reason),
        );
    }
    let retryable = is_retryable_unavailable_reason(&unavailable_reason);

    AppRuntimeDegradedSurfaceDto {
        surface,
        unavailable_reason,
        retryable,
    }
}

fn collapse_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> AppRuntimeUnavailableReasonDto {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    match reason {
        Class::LOCAL_STORE_NOT_OPEN
        | Class::LOCAL_UNLOCK_REQUIRED
        | Class::PLATFORM_UNLOCK_REQUIRED => AppRuntimeUnavailableReasonDto::Locked,
        Class::WORKSPACE_GRANT_REQUIRED
        | Class::RUNTIME_MATERIAL_REQUIRED
        | Class::SPACE_CAPABILITY_REQUIRED => AppRuntimeUnavailableReasonDto::GrantMissing,
        Class::DEVICE_REVOKED
        | Class::DEVICE_MISMATCH
        | Class::SYNC_DEVICE_NOT_GRANTED
        | Class::SYNC_DEVICE_SIGNING_KEY_MISMATCH => AppRuntimeUnavailableReasonDto::DeviceMismatch,
        Class::GRANT_REVOKED
        | Class::MEMBER_REVOKED
        | Class::SPACE_CAPABILITY_MISMATCH
        | Class::WORKSPACE_GRANT_MISMATCH => AppRuntimeUnavailableReasonDto::GrantRevoked,
        Class::ACCOUNT_BINDING_REQUIRED
        | Class::ACCOUNT_MISMATCH
        | Class::RUNTIME_MATERIAL_MISMATCH => AppRuntimeUnavailableReasonDto::AccountMismatch,
        Class::PORTABLE_RECOVERY_REQUIRED => {
            AppRuntimeUnavailableReasonDto::PortableRecoveryRequired
        }
        Class::WORKSPACE_UNAVAILABLE => AppRuntimeUnavailableReasonDto::WorkspaceUnavailable,
        _ => AppRuntimeUnavailableReasonDto::ProviderUnavailable,
    }
}

fn surface_read_diagnostic_stage(
    surface: &AppRuntimeSurfaceDto,
) -> facets_runtime::RuntimeDiagnosticStage {
    match surface {
        AppRuntimeSurfaceDto::Home => facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_HOME_READ,
        AppRuntimeSurfaceDto::Profile | AppRuntimeSurfaceDto::AccountSettings => {
            facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_PROFILE_READ
        }
        AppRuntimeSurfaceDto::Spaces | AppRuntimeSurfaceDto::Documents => {
            facets_runtime::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ
        }
        AppRuntimeSurfaceDto::Runtime
        | AppRuntimeSurfaceDto::Workspace
        | AppRuntimeSurfaceDto::Files => facets_runtime::RuntimeDiagnosticStage::AUTHORITY_READ,
    }
}

fn is_retryable_read_failure(reason: facets_runtime::RuntimeDiagnosticErrorClass) -> bool {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    matches!(
        reason,
        Class::RUNTIME_BUSY
            | Class::STORE_UNAVAILABLE
            | Class::SYNC_CATCHING_UP
            | Class::SYNC_SERVICE_UNAVAILABLE
    )
}

fn is_retryable_unavailable_reason(reason: &AppRuntimeUnavailableReasonDto) -> bool {
    matches!(
        reason,
        AppRuntimeUnavailableReasonDto::ProviderUnavailable
            | AppRuntimeUnavailableReasonDto::WorkspaceUnavailable
    )
}

#[cfg(test)]
mod tests {
    use super::{
        AppRuntimeSurfaceDto, AppRuntimeSurfaceSnapshotDto, AppRuntimeUnavailableReasonDto,
        AppRuntimeUpdatedEventDto,
    };
    use facets_runtime::FacetsRuntime;

    #[test]
    fn authority_denials_are_never_presented_as_a_retryable_provider_outage() {
        let runtime = FacetsRuntime::default();
        for reason in [
            facets_runtime::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
            facets_runtime::RuntimeDiagnosticErrorClass::ACCOUNT_MISMATCH,
            facets_runtime::RuntimeDiagnosticErrorClass::DEVICE_MISMATCH,
            facets_runtime::RuntimeDiagnosticErrorClass::DEVICE_REVOKED,
            facets_runtime::RuntimeDiagnosticErrorClass::GRANT_REVOKED,
            facets_runtime::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            facets_runtime::RuntimeDiagnosticErrorClass::MEMBER_REVOKED,
            facets_runtime::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_REQUIRED,
            facets_runtime::RuntimeDiagnosticErrorClass::PORTABLE_RECOVERY_REQUIRED,
            facets_runtime::RuntimeDiagnosticErrorClass::SPACE_CAPABILITY_MISMATCH,
            facets_runtime::RuntimeDiagnosticErrorClass::SPACE_CAPABILITY_REQUIRED,
            facets_runtime::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
            facets_runtime::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_REQUIRED,
        ] {
            let degraded = super::degraded_surface(&runtime, AppRuntimeSurfaceDto::Spaces, reason);
            assert_ne!(
                degraded.unavailable_reason,
                AppRuntimeUnavailableReasonDto::ProviderUnavailable,
                "{reason:?} must name its own denial rather than the provider bucket"
            );
            assert!(
                !degraded.retryable,
                "{reason:?} is a standing denial and retrying it cannot clear it"
            );
        }
    }

    #[test]
    fn read_failures_keep_a_retryable_provider_reason_for_every_surface() {
        let runtime = FacetsRuntime::default();
        for surface in [
            AppRuntimeSurfaceDto::Home,
            AppRuntimeSurfaceDto::Profile,
            AppRuntimeSurfaceDto::Spaces,
        ] {
            for reason in [
                facets_runtime::RuntimeDiagnosticErrorClass::INVALID_READ_MODEL_JSON,
                facets_runtime::RuntimeDiagnosticErrorClass::NUMERIC_RANGE,
                facets_runtime::RuntimeDiagnosticErrorClass::READ_MODEL_UNAVAILABLE,
                facets_runtime::RuntimeDiagnosticErrorClass::STORE_ERROR,
                facets_runtime::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            ] {
                let degraded = super::degraded_surface(&runtime, surface.clone(), reason);
                assert_eq!(
                    degraded.unavailable_reason,
                    AppRuntimeUnavailableReasonDto::ProviderUnavailable
                );
                assert_eq!(degraded.surface, surface);
                assert!(degraded.retryable);
            }
        }
    }

    #[test]
    fn the_generation_advances_only_for_snapshot_changes_and_a_raced_patch_is_discarded() {
        let before_save = super::current_app_runtime_generation();
        let save = super::app_runtime_updated_event(
            vec![AppRuntimeSurfaceDto::Documents],
            None,
            before_save,
            Vec::new(),
        );
        assert_eq!(
            (save.generation, super::current_app_runtime_generation()),
            (before_save, before_save),
            "a document save must not advance the generation the open editor re-reads on"
        );

        let read_generation = super::current_app_runtime_generation();
        let patch = || {
            Some(AppRuntimeSurfaceSnapshotDto {
                home: None,
                profile: None,
                spaces: None,
            })
        };
        let first = super::app_runtime_updated_event(
            vec![AppRuntimeSurfaceDto::Home],
            patch(),
            read_generation,
            Vec::new(),
        );
        assert!(first.surfaces.is_some());
        let raced = super::app_runtime_updated_event(
            vec![AppRuntimeSurfaceDto::Home],
            patch(),
            read_generation,
            Vec::new(),
        );
        assert!(raced.generation > first.generation);
        assert!(
            raced.surfaces.is_none(),
            "an intervening publication invalidates the patch read"
        );
    }

    #[test]
    fn app_runtime_event_serializes_explicit_null_surface_slots() {
        let event = AppRuntimeUpdatedEventDto {
            generation: 7,
            invalidated: vec![AppRuntimeSurfaceDto::Home],
            surfaces: Some(AppRuntimeSurfaceSnapshotDto {
                home: None,
                profile: None,
                spaces: None,
            }),
            retracted_space_ids: Vec::new(),
        };

        let serialized = serde_json::to_value(event).expect("app-runtime event should serialize");

        assert_eq!(serialized["generation"], 7);
        assert_eq!(
            serialized["surfaces"],
            serde_json::json!({
                "home": null,
                "profile": null,
                "spaces": null,
            })
        );
    }
}
