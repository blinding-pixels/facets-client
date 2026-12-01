use super::{Deserialize, Serialize};
use crate::{OpenSpaceBillingUnavailableReasonDto, SpaceRefusalReasonDto};
use facets_sync::SpaceId;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelSpaceDto {
    pub space_id: SpaceId,
    pub name: String,
    pub color_tone: SpaceToneDto,
    pub membership_role: SpaceMembershipRoleDto,
    pub membership_status: SpaceMembershipStatusDto,
    pub standing: SpaceStandingDto,
    pub cloud_cleanup_status: Option<CloudCleanupStatusDto>,
    pub can_delete: bool,
    pub can_publish: bool,
    pub billing_status: SpacesReadModelBillingStatusDto,
    pub lifecycle_status: SpacesReadModelLifecycleStatusDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceMembershipRoleDto {
    Owner,
    Admin,
    Member,
    Viewer,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceMembershipStatusDto {
    Active,
    Joining,
    Removed,
    Closed,
    DeviceRevoked,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceStandingDto {
    Active,
    ViewOnly,
    Frozen,
    Joining,
    Closed,
    CleaningUp,
    Removed,
    DeviceRevoked,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceInviteRoleDto {
    Admin,
    Member,
    Viewer,
}

impl SpaceInviteRoleDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
            Self::Viewer => "viewer",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceToneDto {
    Primary,
    Blue,
    Green,
    Muted,
}

impl SpaceToneDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Muted => "muted",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelBillingStatusDto {
    pub state: SpaceBillingStateDto,
    pub freeze_reason: Option<SpaceBillingFreezeReasonDto>,
    pub can_manage_billing: bool,
    pub management_unavailable_reason: Option<SpaceBillingManagementUnavailableReasonDto>,
    pub notice: Option<SpaceBillingNoticeDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceBillingNoticeDto {
    Manage,
    FrozenManage,
    FrozenAskOwner,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceBillingStateDto {
    Active,
    Frozen,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceBillingFreezeReasonDto {
    SeatOverage,
    StorageOverage,
    SubscriptionLapsed,
    EntitlementExpired,
    EntitlementUnavailable,
    EntitlementPending,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelLifecycleStatusDto {
    pub admission: Option<SpacesReadModelAdmissionStatusDto>,
    pub document_install: Option<SpacesReadModelDocumentInstallStatusDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelDocumentInstallStatusDto {
    pub admission_epoch: u64,
    pub installed_document_count: u64,
    pub total_document_count: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelAdmissionStatusDto {
    pub state: SpaceAdmissionStateDto,
    pub reason: SpaceAdmissionBlockedReasonDto,
    pub updated_at_unix_ms: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceAdmissionStateDto {
    Blocked,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceAdmissionBlockedReasonDto {
    MemberLimitExceeded,
    SeatOverage,
    SubscriptionLapsed,
    EntitlementExpired,
    EntitlementUnavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceBillingManagementUnavailableReasonDto {
    AccountLinkRequired,
    OwnerAuthorityRequired,
    SpaceBillingUnavailable,
    BillingManagementUnavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelProjectDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
    pub name: String,
    pub visible_order: usize,
    pub is_pinned: bool,
    pub is_accessible: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelMemberDto {
    pub space_id: SpaceId,
    pub member_id: String,
    pub name: String,
    pub email: Option<String>,
    pub picture_data_url: Option<String>,
    pub role: SpaceMembershipRoleDto,
    pub can_remove: bool,
    pub verified: bool,
    pub identity_unconfirmed: bool,
    pub can_verify: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelOpenInviteDto {
    pub space_id: SpaceId,
    pub invite_id: String,
    pub email: Option<String>,
    pub role: SpaceMembershipRoleDto,
    pub expires_at_unix_ms: u64,
    pub delivery: SpaceInviteDeliveryDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceInviteDeliveryDto {
    WaitingForConnection,
    SpaceFull,
    BillingBlocked,
    Sending,
    Sent,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpacesReadModelInvitePolicyDto {
    pub space_id: SpaceId,
    pub can_invite: bool,
    pub default_role: SpaceInviteRoleDto,
    pub available_roles: Vec<SpaceInviteRoleDto>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub helper_text: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpacesReadModelResponseDto {
    pub spaces: Vec<SpacesReadModelSpaceDto>,
    pub projects: Vec<SpacesReadModelProjectDto>,
    pub invite_policies: Vec<SpacesReadModelInvitePolicyDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceDetailReadModelDto {
    pub space: SpacesReadModelSpaceDto,
    pub projects: Vec<SpacesReadModelProjectDto>,
    pub invite_policy: Option<SpacesReadModelInvitePolicyDto>,
    pub members: Vec<SpacesReadModelMemberDto>,
    pub open_invites: Vec<SpacesReadModelOpenInviteDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceDetailRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryPendingSpaceInvitesRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecipientPendingSpaceInviteDto {
    pub invite_id: String,
    pub space_id: SpaceId,
    pub rejoining: bool,
    pub display_space_name: String,
    pub role: SpaceInviteRoleDto,
    pub inviter_display_name: Option<String>,
    pub expires_at_unix_ms: u64,
    pub invite_state: RecipientInviteStateDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum RecipientInviteStateDto {
    Pending,
    PreAdmitted,
    Claimed,
    Revoked,
    Expired,
    Denied,
    Superseded,
    SpaceClosed,
    SentToOldDevice,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum RecipientClaimedInviteProcessingStateDto {
    WaitingForAuthority,
    Processed,
    Unavailable,
    Expired,
    Denied,
    Superseded,
    Cancelled,
    SpaceClosed,
    SentToOldDevice,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RecipientClaimedInviteProcessingDto {
    pub invite_id: String,
    pub space_id: SpaceId,
    pub display_space_name: String,
    pub inviter_display_name: Option<String>,
    pub role: SpaceInviteRoleDto,
    pub accepted_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub processing_state: RecipientClaimedInviteProcessingStateDto,
    pub invite_state: RecipientInviteStateDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DeliveredInviteDiscoveryStatusDto {
    Applied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DeliveredInviteDiscoveryPackageStateDto {
    Materialized,
    AlreadyMaterialized,
    MaterializationFailed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeliveredInviteDiscoveryPackageDto {
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub state: DeliveredInviteDiscoveryPackageStateDto,
    pub reason: Option<crate::DeliveredInviteDiscoveryUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeliveredInviteDiscoveryDto {
    pub attempted_at_unix_ms: u64,
    pub status: DeliveredInviteDiscoveryStatusDto,
    pub unavailable_reason: Option<crate::DeliveredInviteDiscoveryUnavailableReasonDto>,
    pub relay_package_count: Option<usize>,
    pub materialized_invite_count: usize,
    pub packages: Vec<DeliveredInviteDiscoveryPackageDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryPendingSpaceInvitesResponseDto {
    pub invites: Vec<RecipientPendingSpaceInviteDto>,
    pub processing: Vec<RecipientClaimedInviteProcessingDto>,
    pub verification_unavailable_reason: Option<crate::InviteVerificationUnavailableReasonDto>,
    pub discovery: Option<DeliveredInviteDiscoveryDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AcceptSpaceInviteRequestDto {
    pub invite_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AcceptSpaceInviteResponseDto {
    pub status: AcceptSpaceInviteStatusDto,
    pub unavailable_reason: Option<crate::AcceptSpaceInviteUnavailableReasonDto>,
    pub admission: Option<AcceptSpaceInviteAdmissionDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AcceptSpaceInviteAdmissionDto {
    PreAdmitted,
    Claimed,
    AcceptOnAdmittedDevice,
    SentToOldDevice,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AcceptSpaceInviteStatusDto {
    Applied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct InviteSpaceMemberRequestDto {
    pub space_id: SpaceId,
    pub email: String,
    pub role: SpaceInviteRoleDto,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteSpaceRequestDto {
    pub space_id: SpaceId,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CancelSpaceInviteRequestDto {
    pub space_id: SpaceId,
    pub invite_id: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RemoveSpaceMemberRequestDto {
    pub space_id: SpaceId,
    pub member_id: String,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateSpaceMemberRoleRequestDto {
    pub space_id: SpaceId,
    pub member_id: String,
    pub role: SpaceInviteRoleDto,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RetryMembershipActionRequestDto {
    pub space_id: SpaceId,
    pub action_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateSpacePresentationDefaultsDto {
    #[serde(default)]
    pub color_tone: Option<SpaceToneDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProjectPresentationDefaultsDto {
    #[serde(default)]
    pub is_pinned: Option<bool>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateSpaceRequestDto {
    pub name: String,
    pub client_mutation_id: String,
    #[serde(default)]
    pub presentation: Option<CreateSpacePresentationDefaultsDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProjectRequestDto {
    pub space_id: SpaceId,
    pub name: String,
    pub client_mutation_id: String,
    #[serde(default)]
    pub presentation: Option<CreateProjectPresentationDefaultsDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ReorderSpaceProjectsRequestDto {
    pub space_id: SpaceId,
    pub ordered_project_ids: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OpenSpaceRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ForgetSpaceRequestDto {
    pub space_id: SpaceId,
    #[serde(default)]
    pub client_mutation_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OpenSpaceBillingRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountBillingPageDto {
    DeviceLinking,
    PersonalStorage,
    ManageAll,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OpenAccountBillingRequestDto {
    pub page: AccountBillingPageDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateSpaceResponseDto {
    pub status: SpaceProjectMutationStatusDto,
    pub space_id: Option<SpaceId>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub denial_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProjectResponseDto {
    pub status: SpaceProjectMutationStatusDto,
    pub project_id: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub denial_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ReorderSpaceProjectsResponseDto {
    pub status: SpaceProjectMutationStatusDto,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub denial_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ForgetSpaceResponseDto {
    pub status: SpaceProjectMutationStatusDto,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub denial_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OpenSpaceBillingResponseDto {
    pub status: OpenSpaceBillingStatusDto,
    pub unavailable_reason: Option<OpenSpaceBillingUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceProjectMutationStatusDto {
    Applied,
    Replayed,
    Denied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum OpenSpaceBillingStatusDto {
    Opened,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceMembershipMutationResultDto {
    pub status: SpaceMembershipMutationStatusDto,
    pub client_mutation_id: Option<String>,
    pub mutation_kind: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    pub denial_reason: Option<SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceMembershipMutationStatusDto {
    Applied,
    Pending,
    Replayed,
    Denied,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CloudCleanupStatusDto {
    InProgress,
    Done,
    NeedsAttention,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryOwnMemberReturnRequestsRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OwnMemberReturnRequestDto {
    pub space_id: SpaceId,
    pub request_id: String,
    pub verification_words: Vec<String>,
    pub state: OwnMemberReturnRequestStateDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum OwnMemberReturnRequestStateDto {
    AwaitingConfirmation,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryOwnMemberReturnRequestsResponseDto {
    pub requests: Vec<OwnMemberReturnRequestDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceMemberReturnRequestsRequestDto {
    pub space_id: SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PendingMemberReturnRequestDto {
    pub request_id: String,
    pub member_id: String,
    pub role: SpaceMembershipRoleDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceMemberReturnRequestsResponseDto {
    pub requests: Vec<PendingMemberReturnRequestDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ApproveSpaceMemberReturnRequestDto {
    pub space_id: SpaceId,
    pub request_id: String,
    pub words: String,
    pub client_mutation_id: String,
}
