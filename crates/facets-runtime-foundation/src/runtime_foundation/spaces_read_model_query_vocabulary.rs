pub const STRUCTURE_AUTHORITY_EVENT_ID_PREFIX: &str = "space-event";
pub const STRUCTURE_CHILD_ID_PREFIX: &str = "project";
pub const STRUCTURE_SCOPE_ID_PREFIX: &str = "space";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelSpace {
    pub space_id: facets_sync::SpaceId,
    pub name: String,
    pub color_tone: String,
    pub membership_role: String,
    pub membership_status: String,
    pub cloud_cleanup_status: Option<&'static str>,
    pub can_delete: bool,
    pub can_publish: bool,
    pub billing_status: SpacesReadModelBillingStatus,
    pub lifecycle_status: SpacesReadModelLifecycleStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelBillingStatus {
    pub state: String,
    pub freeze_reason: Option<String>,
    pub can_manage_billing: bool,
    pub management_unavailable_reason: Option<SpaceBillingManagementUnavailable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceBillingManagementUnavailable {
    OwnerAuthorityRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpacesReadModelLifecycleStatus {
    pub admission: Option<SpacesReadModelAdmissionStatus>,
    pub document_install: Option<facets_store::SpaceDocumentJoinProgress>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelAdmissionStatus {
    pub state: String,
    pub reason: String,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelProject {
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: String,
    pub name: String,
    pub visible_order: usize,
    pub is_pinned: bool,
    pub is_accessible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelMember {
    pub space_id: facets_sync::SpaceId,
    pub member_id: String,
    pub account_subject: String,
    pub is_me: bool,
    pub name: String,
    pub email: Option<String>,
    pub picture_data_url: Option<String>,
    pub role: String,
    pub can_remove: bool,
    pub verified: bool,
    pub identity_unconfirmed: bool,
    pub can_verify: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelInvitePolicy {
    pub space_id: facets_sync::SpaceId,
    pub can_invite: bool,
    pub default_role: String,
    pub available_roles: Vec<String>,
    pub unavailable_reason: Option<crate::SyncGateRefusal>,
    pub helper_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuerySpacesReadModelResponse {
    pub spaces: Vec<SpacesReadModelSpace>,
    pub projects: Vec<SpacesReadModelProject>,
    pub invite_policies: Vec<SpacesReadModelInvitePolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceDetailReadModel {
    pub space: SpacesReadModelSpace,
    pub projects: Vec<SpacesReadModelProject>,
    pub invite_policy: Option<SpacesReadModelInvitePolicy>,
    pub members: Vec<SpacesReadModelMember>,
    pub open_invites: Vec<SpacesReadModelOpenInvite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceInviteDelivery {
    WaitingForConnection,
    SpaceFull,
    BillingBlocked,
    Sending,
    Sent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacesReadModelOpenInvite {
    pub space_id: facets_sync::SpaceId,
    pub invite_id: String,
    pub email: Option<String>,
    pub role: String,
    pub expires_at_unix_ms: u64,
    pub delivery: SpaceInviteDelivery,
}
