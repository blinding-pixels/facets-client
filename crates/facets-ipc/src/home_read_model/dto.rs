use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum HomeReadModelNotificationScopeDto {
    Local,
    Network,
}

impl HomeReadModelNotificationScopeDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Network => "network",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum HomeReadModelNotificationReasonDto {
    #[serde(rename = "space-invite-received")]
    SpaceInviteReceived,
    #[serde(rename = "space-invite-accepted")]
    SpaceInviteAccepted,
    #[serde(rename = "space-invite-processed")]
    SpaceInviteProcessed,
    #[serde(rename = "space-invite-expired")]
    SpaceInviteExpired,
    #[serde(rename = "space-invite-revoked")]
    SpaceInviteRevoked,
    #[serde(rename = "space-invite-denied")]
    SpaceInviteDenied,
    #[serde(rename = "membership-action-not-applied")]
    MembershipActionNotApplied,
    #[serde(rename = "sync-conflicting-carrier")]
    SyncConflictingCarrier,
    #[serde(rename = "file-deleted-before-attach")]
    FileDeletedBeforeAttach,
    #[serde(rename = "membership-removal-stuck")]
    MembershipRemovalStuck,
    #[serde(rename = "space-invite-not-sent")]
    SpaceInviteNotSent,
    #[serde(rename = "account-recovered")]
    AccountRecovered,
    #[serde(rename = "teammate-activity")]
    TeammateActivity,
}

impl HomeReadModelNotificationReasonDto {
    pub const ALL: [Self; 13] = [
        Self::SpaceInviteReceived,
        Self::SpaceInviteAccepted,
        Self::SpaceInviteProcessed,
        Self::SpaceInviteExpired,
        Self::SpaceInviteRevoked,
        Self::SpaceInviteDenied,
        Self::MembershipActionNotApplied,
        Self::SyncConflictingCarrier,
        Self::FileDeletedBeforeAttach,
        Self::MembershipRemovalStuck,
        Self::SpaceInviteNotSent,
        Self::AccountRecovered,
        Self::TeammateActivity,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SpaceInviteReceived => "space-invite-received",
            Self::SpaceInviteAccepted => "space-invite-accepted",
            Self::SpaceInviteProcessed => "space-invite-processed",
            Self::SpaceInviteExpired => "space-invite-expired",
            Self::SpaceInviteRevoked => "space-invite-revoked",
            Self::SpaceInviteDenied => "space-invite-denied",
            Self::MembershipActionNotApplied => "membership-action-not-applied",
            Self::SyncConflictingCarrier => "sync-conflicting-carrier",
            Self::FileDeletedBeforeAttach => "file-deleted-before-attach",
            Self::MembershipRemovalStuck => "membership-removal-stuck",
            Self::SpaceInviteNotSent => "space-invite-not-sent",
            Self::AccountRecovered => "account-recovered",
            Self::TeammateActivity => "teammate-activity",
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct HomeReadModelNotificationDto {
    pub notification_id: String,
    pub space_id: Option<SpaceId>,
    pub reason: HomeReadModelNotificationReasonDto,
    pub entity_kind: Option<String>,
    pub entity_id: Option<String>,
    pub summary: HomeReadModelNotificationSummaryDto,
    #[serde(default)]
    pub target: Option<HomeReadModelNotificationTargetDto>,
    pub notification_scope: HomeReadModelNotificationScopeDto,
    pub read_at: Option<String>,
    pub created_at: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct HomeReadModelNotificationSummaryDto {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub display_space_name: Option<String>,
    #[serde(default)]
    pub member_name: Option<String>,
    #[serde(default)]
    pub route_path: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct HomeReadModelNotificationTargetDto {
    pub space_id: SpaceId,
    pub source_project_id: Option<String>,
    pub surface: Option<String>,
    pub item_id: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryHomeReadModelRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryHomeReadModelResponseDto {
    pub notifications: Vec<HomeReadModelNotificationDto>,
    pub quick_thoughts: Vec<QuickThoughtDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuickThoughtDto {
    pub thought_id: String,
    pub text: String,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::HomeReadModelNotificationScopeDto;

    #[test]
    fn notification_scopes_keep_the_closed_wire_contract() {
        let cases = [
            (HomeReadModelNotificationScopeDto::Local, "local"),
            (HomeReadModelNotificationScopeDto::Network, "network"),
        ];

        for (scope, expected) in cases {
            assert_eq!(serde_json::to_value(scope).unwrap(), expected);
            assert_eq!(
                serde_json::from_value::<HomeReadModelNotificationScopeDto>(expected.into())
                    .unwrap(),
                scope
            );
            assert_eq!(scope.as_str(), expected);
        }

        for invalid in ["account", "workspace-secret"] {
            assert!(
                serde_json::from_value::<HomeReadModelNotificationScopeDto>(invalid.into())
                    .is_err()
            );
        }
    }
}
