use crate::HostRefusalReason;
use crate::{
    status::{command_from_report, status_from_runtime, BackendCommandStatusDto},
    unix_ms_to_iso, BackendCommandDto,
};
use facets_runtime::{
    FacetsRuntime, RuntimeIdentityAssertionPublicationSnapshot, RuntimeProfileRegistrationIntent,
};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountBootstrapStatusDto {
    pub local_bootstrap_state: String,
    pub onboarding_complete: bool,
    pub account: Option<LocalAccountSummaryDto>,
    pub binding_statement: Option<AccountVaultBindingStatementDto>,
    pub recovery_phrase: RecoveryPhraseConfirmationStatusDto,
    pub account_link: AccountLinkStatusDto,
    pub identity_assertion: Option<IdentityAssertionPublicationStatusDto>,
    pub profile: Option<ProfileMetadataDto>,
    pub avatar: ProfileAvatarStatusDto,
    pub retirement_reason: Option<crate::DeviceRetirementReasonDto>,
    pub first_run_step: Option<FirstRunStepDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FirstRunStepDto {
    Notifications,
    FirstSpace,
}

impl From<facets_store::FirstRunStep> for FirstRunStepDto {
    fn from(step: facets_store::FirstRunStep) -> Self {
        match step {
            facets_store::FirstRunStep::Notifications => Self::Notifications,
            facets_store::FirstRunStep::FirstSpace => Self::FirstSpace,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FinishFirstRunStepRequestDto {
    pub step: FirstRunStepDto,
}

pub fn finish_first_run_step(
    runtime: &FacetsRuntime,
    request: FinishFirstRunStepRequestDto,
) -> BackendCommandDto {
    command_from_report(
        "account-finish-first-run-step",
        runtime,
        runtime.account().finish_first_run_step(match request.step {
            FirstRunStepDto::Notifications => facets_store::FirstRunStep::Notifications,
            FirstRunStepDto::FirstSpace => facets_store::FirstRunStep::FirstSpace,
        }),
    )
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ProfileAvatarStateDto {
    Initials,
    Custom,
    CustomSetElsewhere,
    Unavailable,
}

impl From<facets_runtime::RuntimeProfileAvatarState> for ProfileAvatarStateDto {
    fn from(state: facets_runtime::RuntimeProfileAvatarState) -> Self {
        match state {
            facets_runtime::RuntimeProfileAvatarState::Initials => Self::Initials,
            facets_runtime::RuntimeProfileAvatarState::Custom => Self::Custom,
            facets_runtime::RuntimeProfileAvatarState::CustomSetElsewhere => {
                Self::CustomSetElsewhere
            }
            facets_runtime::RuntimeProfileAvatarState::Unavailable => Self::Unavailable,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ProfileAvatarEditStatusDto {
    Selected,
    Dismissed,
    Unavailable,
}

impl From<facets_runtime::RuntimeProfileAvatarEditStatus> for ProfileAvatarEditStatusDto {
    fn from(status: facets_runtime::RuntimeProfileAvatarEditStatus) -> Self {
        match status {
            facets_runtime::RuntimeProfileAvatarEditStatus::Selected => Self::Selected,
            facets_runtime::RuntimeProfileAvatarEditStatus::Unavailable => Self::Unavailable,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProfileAvatarStatusDto {
    pub state: ProfileAvatarStateDto,
    pub preview_data_url: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProfileAvatarEditResultDto {
    pub status: ProfileAvatarEditStatusDto,
    pub command: BackendCommandDto,
    pub session_id: Option<String>,
    pub preview_data_url: Option<String>,
    pub pixel_width: Option<u32>,
    pub pixel_height: Option<u32>,
    pub crop: ProfileAvatarCropDto,
    pub unavailable_reason: Option<crate::ProfileAvatarUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProfileAvatarCropDto {
    pub x_bps: u16,
    pub y_bps: u16,
    pub size_bps: u16,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CommitProfileAvatarRequestDto {
    pub session_id: String,
    pub crop: ProfileAvatarCropDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CancelProfileAvatarEditRequestDto {
    pub session_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct IdentityAssertionPublicationStatusDto {
    pub state: String,
    pub unavailable_reason: Option<crate::InviteVerificationUnavailableReasonDto>,
    pub updated_at: Option<String>,
    pub published_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountLinkStatusDto {
    pub state: AccountLinkStateDto,
    pub unavailable_reason: Option<crate::SyncLinkUnavailableReasonDto>,
    pub linked_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountLinkStateDto {
    NotLinked,
    Linked,
    LinkUnavailable,
    RestoreRelinkRequired,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct LocalAccountSummaryDto {
    pub facets_account_id: String,
    pub vault_lineage_id: String,
    pub device_id: String,
    pub created_at: String,
    pub onboarding_completed_at: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountVaultBindingStatementDto {
    pub binding_version: u64,
    pub facets_account_id: String,
    pub vault_lineage_id: String,
    pub device_id: String,
    pub created_at: String,
    pub lineage_state: String,
    pub platform_unlock_key_fingerprint: String,
    pub binding_public_key: String,
    pub signed_payload: String,
    pub signature: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecoveryPhraseConfirmationStatusDto {
    pub state: String,
    pub revealed_at: Option<String>,
    pub confirmed_at: Option<String>,
    pub challenge_slots: Vec<RecoveryPhraseWordSlotDto>,
    pub requires_fresh_proof: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecoveryPhraseWordSlotDto {
    pub position: usize,
    pub expected_word_length: usize,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecoveryPhraseFlowResultDto {
    pub status: RecoveryPhraseFlowStatusDto,
    pub command: BackendCommandDto,
    pub unavailable_reason: Option<crate::RecoveryPhraseUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum RecoveryPhraseFlowStatusDto {
    Confirmed,
    Dismissed,
    Failed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateProfileNameRequestDto {
    pub first_name: String,
    pub last_name: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SaveProfileRegistrationIntentRequestDto {
    pub profile: ProfileMetadataDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProfileMetadataDto {
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub profile_picture_ref: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateSyncLinkChallengeRequestDto {
    #[serde(default)]
    pub website_base_url: Option<String>,
    #[serde(default)]
    pub prefill_email: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SyncLinkChallengeDto {
    pub link_challenge_id: String,
    pub facets_account_id: String,
    pub device_id: String,
    pub account_public_key: String,
    pub account_public_key_commitment: String,
    pub device_public_key_commitment: String,
    pub challenge_nonce: String,
    pub callback_uri: String,
    pub short_code: String,
    pub website_url: String,
    pub expires_at: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SyncLinkChallengeResultDto {
    pub status: SyncLinkChallengeStatusDto,
    pub challenge: Option<SyncLinkChallengeDto>,
    pub unavailable_reason: Option<crate::SyncLinkUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncLinkChallengeStatusDto {
    Ready,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PollSyncLinkOutcomeRequestDto {
    pub link_challenge_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PollSyncLinkOutcomeResultDto {
    pub status: SyncLinkOutcomeStatusDto,
    pub unavailable_reason: Option<crate::SyncLinkUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncLinkOutcomeStatusDto {
    Pending,
    Completed,
    Unavailable,
}

pub fn query_account_status(runtime: &FacetsRuntime) -> AccountBootstrapStatusDto {
    match runtime.account().query_account_bootstrap_record() {
        Ok(record) => account_status_from_record(runtime, record),
        Err(error) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "native-account-ceremony",
                    facets_runtime::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
            AccountBootstrapStatusDto {
                local_bootstrap_state: "unavailable".to_string(),
                ..account_status_from_record(runtime, None)
            }
        }
    }
}

fn account_status_from_record(
    runtime: &FacetsRuntime,
    record: Option<facets_store::StoredLocalAccountBootstrapRecord>,
) -> AccountBootstrapStatusDto {
    let locked_onboarded = record.is_none()
        && runtime.authority().state() == facets_runtime::LocalRuntimeState::Locked
        && runtime.account().has_persisted_vault_authority() == Ok(true);
    let binding_statement = record
        .as_ref()
        .and_then(|record| binding_statement_from_record(runtime, record));
    let account = record.as_ref().and_then(|record| {
        Some(LocalAccountSummaryDto {
            facets_account_id: record.facets_account_id.clone(),
            vault_lineage_id: record.vault_lineage_id.clone()?,
            device_id: record.device_id.clone(),
            created_at: unix_ms_to_iso(record.created_at_unix_ms),
            onboarding_completed_at: record.onboarding_completed_at_unix_ms.map(unix_ms_to_iso),
        })
    });
    let local_bootstrap_state = record
        .as_ref()
        .map(|record| record.bootstrap_state.as_str().to_string())
        .unwrap_or_else(|| {
            if locked_onboarded {
                "bootstrap-complete".to_string()
            } else if runtime.authority().state() == facets_runtime::LocalRuntimeState::Locked
                && runtime.account().has_persisted_vault_authority().is_err()
            {
                "unavailable".to_string()
            } else {
                "uninitialized".to_string()
            }
        });
    let recovery_state = match record.as_ref() {
        None if locked_onboarded => "confirmed".to_string(),
        None => "not-started".to_string(),
        Some(record) if record.recovery_phrase_confirmed_at_unix_ms.is_some() => {
            "confirmed".to_string()
        }
        Some(record) if record.recovery_phrase_revealed_at_unix_ms.is_some() => {
            "confirmation-required".to_string()
        }
        Some(_) => "not-started".to_string(),
    };
    let profile = record.as_ref().and_then(profile_from_record);

    let account_link =
        account_link_status_from_runtime(runtime, record.as_ref(), binding_statement.is_some());
    let identity_assertion = identity_assertion_status_from_runtime(
        runtime,
        record.as_ref(),
        binding_statement.is_some(),
    );

    let (retirement_reason, local_bootstrap_state) =
        match runtime.account().query_device_retirement() {
            Ok(retirement) => (
                retirement.map(crate::DeviceRetirementReasonDto::from),
                local_bootstrap_state,
            ),
            Err(facets_runtime::RuntimeCommandReport { .. }) => (None, "unavailable".to_string()),
        };
    AccountBootstrapStatusDto {
        retirement_reason,
        first_run_step: record
            .as_ref()
            .and_then(|record| record.first_run_step)
            .map(FirstRunStepDto::from),
        local_bootstrap_state,
        onboarding_complete: locked_onboarded
            || record
                .as_ref()
                .and_then(|record| record.onboarding_completed_at_unix_ms)
                .is_some(),
        account,
        binding_statement,
        recovery_phrase: RecoveryPhraseConfirmationStatusDto {
            state: recovery_state,
            revealed_at: record
                .as_ref()
                .and_then(|record| record.recovery_phrase_revealed_at_unix_ms)
                .map(unix_ms_to_iso),
            confirmed_at: record
                .as_ref()
                .and_then(|record| record.recovery_phrase_confirmed_at_unix_ms)
                .map(unix_ms_to_iso),
            challenge_slots: vec![
                RecoveryPhraseWordSlotDto {
                    position: 3,
                    expected_word_length: 0,
                },
                RecoveryPhraseWordSlotDto {
                    position: 7,
                    expected_word_length: 0,
                },
                RecoveryPhraseWordSlotDto {
                    position: 11,
                    expected_word_length: 0,
                },
            ],
            requires_fresh_proof: true,
        },
        account_link,
        identity_assertion,
        profile,
        avatar: profile_avatar_status(runtime.profile_avatar().query_profile_avatar_status()),
    }
}

pub fn profile_avatar_edit_result(
    runtime: &FacetsRuntime,
    report: facets_runtime::RuntimeProfileAvatarEditReport,
) -> ProfileAvatarEditResultDto {
    ProfileAvatarEditResultDto {
        status: report.status.into(),
        unavailable_reason: report.command.reason.map(profile_avatar_unavailable_reason),
        command: profile_avatar_command_from_report("profile-avatar-edit", runtime, report.command),
        session_id: report.session_id,
        preview_data_url: report.preview_data_url,
        pixel_width: report.pixel_width,
        pixel_height: report.pixel_height,
        crop: ProfileAvatarCropDto {
            x_bps: report.crop_x_bps,
            y_bps: report.crop_y_bps,
            size_bps: report.crop_size_bps,
        },
    }
}

pub fn profile_avatar_edit_dismissed(runtime: &FacetsRuntime) -> ProfileAvatarEditResultDto {
    ProfileAvatarEditResultDto {
        status: ProfileAvatarEditStatusDto::Dismissed,
        command: BackendCommandDto {
            command: "profile-avatar-edit".into(),
            status: BackendCommandStatusDto::Applied,
            unavailable_reason: None,
            backend: status_from_runtime(runtime),
        },
        session_id: None,
        preview_data_url: None,
        pixel_width: None,
        pixel_height: None,
        crop: ProfileAvatarCropDto {
            x_bps: 0,
            y_bps: 0,
            size_bps: 0,
        },
        unavailable_reason: None,
    }
}

pub fn commit_profile_avatar(
    runtime: &FacetsRuntime,
    request: CommitProfileAvatarRequestDto,
) -> BackendCommandDto {
    profile_avatar_command_from_report(
        "commit-profile-avatar",
        runtime,
        runtime.profile_avatar().commit_profile_avatar_edit(
            &request.session_id,
            facets_runtime::RuntimeProfileAvatarCrop {
                x_bps: request.crop.x_bps,
                y_bps: request.crop.y_bps,
                size_bps: request.crop.size_bps,
            },
        ),
    )
}

pub fn cancel_profile_avatar_edit(
    runtime: &FacetsRuntime,
    request: CancelProfileAvatarEditRequestDto,
) -> BackendCommandDto {
    profile_avatar_command_from_report(
        "cancel-profile-avatar-edit",
        runtime,
        runtime
            .profile_avatar()
            .cancel_profile_avatar_edit(&request.session_id),
    )
}

pub fn remove_profile_avatar(runtime: &FacetsRuntime) -> BackendCommandDto {
    profile_avatar_command_from_report(
        "remove-profile-avatar",
        runtime,
        runtime.profile_avatar().remove_profile_avatar(),
    )
}

fn profile_avatar_status(
    status: facets_runtime::RuntimeProfileAvatarStatus,
) -> ProfileAvatarStatusDto {
    ProfileAvatarStatusDto {
        state: status.state.into(),
        preview_data_url: status.preview_data_url,
    }
}

fn identity_assertion_status_from_runtime(
    runtime: &FacetsRuntime,
    record: Option<&facets_store::StoredLocalAccountBootstrapRecord>,
    binding_statement_available: bool,
) -> Option<IdentityAssertionPublicationStatusDto> {
    let record = record?;
    if record.onboarding_completed_at_unix_ms.is_none() || !binding_statement_available {
        return None;
    }
    match runtime
        .identity()
        .load_identity_assertion_publication_snapshot(&record.facets_account_id)
    {
        Ok(Some(snapshot)) => Some(identity_assertion_status(snapshot)),
        Ok(None) => Some(IdentityAssertionPublicationStatusDto {
            state: "pending".into(),
            unavailable_reason: Some(crate::InviteVerificationUnavailableReasonDto::Pending),
            updated_at: None,
            published_at: None,
        }),
        Err(report) => Some(IdentityAssertionPublicationStatusDto {
            state: "failed".into(),
            unavailable_reason: report.reason.and_then(|reason| {
                crate::InviteVerificationUnavailableReasonDto::from_str(reason.as_str())
            }),
            updated_at: None,
            published_at: None,
        }),
    }
}

fn identity_assertion_status(
    snapshot: RuntimeIdentityAssertionPublicationSnapshot,
) -> IdentityAssertionPublicationStatusDto {
    IdentityAssertionPublicationStatusDto {
        state: snapshot.state.into(),
        unavailable_reason: snapshot
            .unavailable_reason
            .as_deref()
            .and_then(crate::InviteVerificationUnavailableReasonDto::from_str),
        updated_at: snapshot.updated_at_unix_ms.map(unix_ms_to_iso),
        published_at: snapshot.published_at_unix_ms.map(unix_ms_to_iso),
    }
}

fn account_link_status_from_runtime(
    runtime: &FacetsRuntime,
    record: Option<&facets_store::StoredLocalAccountBootstrapRecord>,
    binding_statement_available: bool,
) -> AccountLinkStatusDto {
    let Some(record) = record else {
        return account_link_status(AccountLinkStateDto::NotLinked, None, None);
    };
    if record.onboarding_completed_at_unix_ms.is_none() || !binding_statement_available {
        return account_link_status(AccountLinkStateDto::NotLinked, None, None);
    }
    match runtime.account().account_remote_authority_linked() {
        Ok(true) => {
            return account_link_status(
                AccountLinkStateDto::Linked,
                None,
                record.onboarding_completed_at_unix_ms.map(unix_ms_to_iso),
            );
        }
        Ok(false) => {}
        Err(report) => {
            return account_link_status(
                AccountLinkStateDto::LinkUnavailable,
                report.reason.and_then(|reason| {
                    crate::SyncLinkUnavailableReasonDto::from_str(reason.as_str())
                }),
                None,
            );
        }
    }
    match runtime
        .runtime_authority()
        .has_paused_space_grants(&record.vault_id)
    {
        Ok(true) => account_link_status(AccountLinkStateDto::RestoreRelinkRequired, None, None),
        Ok(false) => account_link_status(AccountLinkStateDto::NotLinked, None, None),
        Err(report) => account_link_status(
            AccountLinkStateDto::LinkUnavailable,
            report
                .reason
                .and_then(|reason| crate::SyncLinkUnavailableReasonDto::from_str(reason.as_str())),
            None,
        ),
    }
}

fn account_link_status(
    state: AccountLinkStateDto,
    unavailable_reason: Option<crate::SyncLinkUnavailableReasonDto>,
    linked_at: Option<String>,
) -> AccountLinkStatusDto {
    AccountLinkStatusDto {
        state,
        unavailable_reason,
        linked_at,
    }
}

pub fn create_sync_link_challenge(
    runtime: &FacetsRuntime,
    request: CreateSyncLinkChallengeRequestDto,
    callback: facets_runtime::RuntimeSyncLinkCallback,
) -> SyncLinkChallengeResultDto {
    match runtime.account().create_sync_link_challenge(
        request.website_base_url.as_deref(),
        request.prefill_email.as_deref(),
        callback,
    ) {
        Ok(challenge) => SyncLinkChallengeResultDto {
            status: SyncLinkChallengeStatusDto::Ready,
            challenge: Some(sync_link_challenge_from_runtime(challenge)),
            unavailable_reason: None,
        },
        Err(report) => SyncLinkChallengeResultDto {
            status: SyncLinkChallengeStatusDto::Unavailable,
            challenge: None,
            unavailable_reason: report
                .reason
                .and_then(|reason| crate::SyncLinkUnavailableReasonDto::from_str(reason.as_str())),
        },
    }
}

pub fn begin_account_bootstrap(
    runtime: &FacetsRuntime,
    request: SaveProfileRegistrationIntentRequestDto,
) -> BackendCommandDto {
    let intent = RuntimeProfileRegistrationIntent {
        first_name: request.profile.first_name,
        last_name: request.profile.last_name,
        email: request.profile.email,
        profile_picture_ref: request.profile.profile_picture_ref,
    };
    command_from_report(
        "account-begin-bootstrap",
        runtime,
        runtime
            .account()
            .begin_local_account_bootstrap_with_profile(Some(&intent)),
    )
}

pub fn recovery_phrase_flow_result(
    runtime: &FacetsRuntime,
    status: RecoveryPhraseFlowStatusDto,
    unavailable_reason: Option<&'static str>,
) -> RecoveryPhraseFlowResultDto {
    recovery_phrase_flow_result_with_reason(
        runtime,
        status,
        unavailable_reason,
        unavailable_reason.and_then(
            <crate::RecoveryPhraseUnavailableReasonDto as crate::HostRefusalReason>::from_str,
        ),
    )
}

pub fn recovery_phrase_confirmation_failed_result(
    runtime: &FacetsRuntime,
    unavailable_reason: &'static str,
) -> RecoveryPhraseFlowResultDto {
    recovery_phrase_flow_result_with_reason(
        runtime,
        RecoveryPhraseFlowStatusDto::Failed,
        Some(unavailable_reason),
        Some(
            crate::RecoveryPhraseUnavailableReasonDto::recovery_phrase_unavailable_reason_for_failed_confirmation(
                unavailable_reason,
            ),
        ),
    )
}

fn recovery_phrase_flow_result_with_reason(
    runtime: &FacetsRuntime,
    status: RecoveryPhraseFlowStatusDto,
    unavailable_reason: Option<&'static str>,
    typed_reason: Option<crate::RecoveryPhraseUnavailableReasonDto>,
) -> RecoveryPhraseFlowResultDto {
    RecoveryPhraseFlowResultDto {
        status,
        command: BackendCommandDto {
            command: "account-reveal-recovery-phrase".into(),
            status: if unavailable_reason.is_some() {
                BackendCommandStatusDto::Unavailable
            } else {
                BackendCommandStatusDto::Applied
            },
            unavailable_reason: unavailable_reason.map(str::to_string),
            backend: status_from_runtime(runtime),
        },
        unavailable_reason: typed_reason,
    }
}

pub fn save_profile_registration_intent(
    runtime: &FacetsRuntime,
    request: SaveProfileRegistrationIntentRequestDto,
) -> BackendCommandDto {
    command_from_report(
        "account-save-profile-intent",
        runtime,
        runtime
            .account()
            .save_profile_registration_intent(&RuntimeProfileRegistrationIntent {
                first_name: request.profile.first_name,
                last_name: request.profile.last_name,
                email: request.profile.email,
                profile_picture_ref: request.profile.profile_picture_ref,
            }),
    )
}

pub fn update_profile_name(
    runtime: &FacetsRuntime,
    request: UpdateProfileNameRequestDto,
) -> BackendCommandDto {
    command_from_report(
        "account-update-profile-name",
        runtime,
        runtime
            .account()
            .update_profile_name(&request.first_name, &request.last_name),
    )
}

fn binding_statement_from_record(
    runtime: &FacetsRuntime,
    record: &facets_store::StoredLocalAccountBootstrapRecord,
) -> Option<AccountVaultBindingStatementDto> {
    Some(AccountVaultBindingStatementDto {
        binding_version: 1,
        facets_account_id: record.facets_account_id.clone(),
        vault_lineage_id: record.vault_lineage_id.clone()?,
        device_id: record.device_id.clone(),
        created_at: unix_ms_to_iso(record.binding_created_at_unix_ms?),
        lineage_state: "active".to_string(),
        platform_unlock_key_fingerprint: match facets_crypto::PlatformUnlockPublicKey::from_base64(
            record.platform_unlock_public_key.as_deref()?,
        ) {
            Ok(key) => key,
            Err(error) => {
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "native-account-ceremony",
                        facets_runtime::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                        facets_runtime::RuntimeDiagnosticErrorClass::ipc_account_binding_public_key_diagnostic_class(&error),
                        false,
                    );
                return None;
            }
        }
        .fingerprint(),
        binding_public_key: record.binding_public_key_base64.clone()?,
        signed_payload: record.binding_payload_base64.clone()?,
        signature: record.binding_signature_base64.clone()?,
    })
}

fn profile_from_record(
    record: &facets_store::StoredLocalAccountBootstrapRecord,
) -> Option<ProfileMetadataDto> {
    Some(ProfileMetadataDto {
        first_name: record.profile_first_name.clone()?,
        last_name: record.profile_last_name.clone().unwrap_or_default(),
        email: record.profile_email.clone(),
        profile_picture_ref: record.profile_picture_ref.clone(),
    })
}

pub fn sync_link_challenge_from_runtime(
    challenge: facets_runtime::RuntimeSyncLinkChallenge,
) -> SyncLinkChallengeDto {
    SyncLinkChallengeDto {
        link_challenge_id: challenge.link_challenge_id,
        facets_account_id: challenge.facets_account_id,
        device_id: challenge.device_id,
        account_public_key: challenge.account_public_key,
        account_public_key_commitment: challenge.account_public_key_commitment,
        device_public_key_commitment: challenge.device_public_key_commitment,
        challenge_nonce: challenge.challenge_nonce,
        callback_uri: challenge.callback_uri,
        short_code: challenge.short_code,
        website_url: challenge.website_url,
        expires_at: unix_ms_to_iso(challenge.expires_at_unix_ms),
    }
}

impl std::fmt::Debug for SaveProfileRegistrationIntentRequestDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SaveProfileRegistrationIntentRequestDto")
            .field("profile", &"<redacted>")
            .finish()
    }
}

impl std::fmt::Debug for CreateSyncLinkChallengeRequestDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CreateSyncLinkChallengeRequestDto")
            .field("website_base_url", &self.website_base_url)
            .field(
                "prefill_email",
                &self.prefill_email.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

fn profile_avatar_command_from_report(
    command: &'static str,
    runtime: &FacetsRuntime,
    report: facets_runtime::RuntimeCommandReport,
) -> BackendCommandDto {
    let reason = report.reason.map(profile_avatar_unavailable_reason);
    let mut response = command_from_report(command, runtime, report);
    response.unavailable_reason = reason.map(|reason| reason.as_str().to_string());
    response
}

fn profile_avatar_unavailable_reason(
    reason: facets_runtime::RuntimeDiagnosticErrorClass,
) -> crate::ProfileAvatarUnavailableReasonDto {
    use crate::ProfileAvatarUnavailableReasonDto as Reason;
    use facets_runtime::RuntimeDiagnosticErrorClass as Diagnostic;
    if matches!(
        reason,
        Diagnostic::LOCKED | Diagnostic::LOCAL_UNLOCK_REQUIRED
    ) {
        return Reason::LocalStoreLocked;
    }
    Reason::from_str(reason.as_str()).unwrap_or(Reason::Unavailable)
}
