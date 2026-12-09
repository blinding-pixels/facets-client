use facets_store::AccountNotification;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use super::BackgroundDenial;

pub use facets_runtime_foundation::runtime_foundation::background_delivery_contracts::InviteHomeNotificationDetails;
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProductHomeNotificationDetails {
    Invite(InviteHomeNotificationDetails),
    MembershipRetry { action_id: String },
    AccountRecovery,
    LocalSpaceNotice(LocalSpaceNoticeKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalSpaceNoticeKind {
    ConflictingCarrier,
    LinkedFileDeletedBeforeAttach,
    MembershipRemovalStuck,
    InviteNotSent,
}

impl LocalSpaceNoticeKind {
    fn reason(self) -> &'static str {
        match self {
            Self::ConflictingCarrier => "sync-conflicting-carrier",
            Self::LinkedFileDeletedBeforeAttach => "file-deleted-before-attach",
            Self::MembershipRemovalStuck => "membership-removal-stuck",
            Self::InviteNotSent => "space-invite-not-sent",
        }
    }
}

pub use facets_runtime_foundation::runtime_foundation::background_delivery_contracts::ConflictingCarrierNotificationDetails;

pub(super) fn current_iso_timestamp() -> Result<String, crate::RuntimeDiagnosticErrorClass> {
    OffsetDateTime::from(facets_clock_entropy::wall_now()).format(&Rfc3339).map_err(|error| {
 if matches!(error,time::error::Format::InsufficientTypeInformation {..}) { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_INFORMATION_MISSING }
 else if let time::error::Format::InvalidComponent(component) = &error {
  if *component == "year" { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_YEAR_INVALID } else if *component == "offset_second" { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_OFFSET_SECOND_INVALID } else { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_COMPONENT_UNKNOWN }
 } else if matches!(error,time::error::Format::ComponentRange(_)) { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_RANGE }
 else if let time::error::Format::StdIo(error) = &error { crate::IoFailureSite::NotificationTimestampFormatIo.class(error.kind()) }
 else { crate::RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_FORMAT_UNKNOWN }
})
}

const INVITE_NOTIFICATION_REASONS: [&str; 6] = [
    "space-invite-received",
    "space-invite-accepted",
    "space-invite-processed",
    "space-invite-expired",
    "space-invite-revoked",
    "space-invite-denied",
];

pub(super) fn invite_notification_reason(notification_id: &str) -> Option<(&'static str, &str)> {
    let (reason, invite_id) = notification_id.split_once(':')?;
    let canonical_reason = INVITE_NOTIFICATION_REASONS
        .into_iter()
        .find(|known| *known == reason)?;
    if invite_id.trim().is_empty() {
        return None;
    }
    Some((canonical_reason, invite_id))
}

pub(super) fn account_notification_row(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    notification_id: &str,
    space_id: Option<&facets_sync::SpaceId>,
    route_path: Option<&str>,
    title: &str,
    body: &str,
    details: &ProductHomeNotificationDetails,
) -> Result<Option<AccountNotification>, BackgroundDenial> {
    use crate::RuntimeDiagnosticErrorClass as Class;
    let refuse = |class: Class| {
        diagnostics.record_runtime_local_failure(
            class.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            class,
            false,
        );
        BackgroundDenial::Unavailable
    };
    let (space_id, reason, entity_kind, entity_id, scope, timestamp_class) = match details {
        ProductHomeNotificationDetails::Invite(_) => {
            let Some((reason, invite_id)) = invite_notification_reason(notification_id) else {
                return Ok(None);
            };
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_INVITE_FAILED;
            (
                space_id,
                reason,
                "space-invite",
                invite_id,
                "network",
                timestamp,
            )
        }
        ProductHomeNotificationDetails::MembershipRetry { action_id } => {
            if space_id.is_none() || action_id.trim().is_empty() {
                return Err(refuse(
                    Class::NOTIFICATION_ENQUEUE_COMMIT_MEMBERSHIP_RETRY_ROW_MISSING,
                ));
            }
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_MEMBERSHIP_RETRY_FAILED;
            let reason = "membership-action-not-applied";
            (
                space_id,
                reason,
                "membership-retry",
                action_id.as_str(),
                "network",
                timestamp,
            )
        }
        ProductHomeNotificationDetails::LocalSpaceNotice(kind) => {
            let reason = kind.reason();
            let notice_key = notification_id
                .strip_prefix(reason)
                .and_then(|rest| rest.strip_prefix(':'))
                .filter(|key| space_id.is_some() && !key.trim().is_empty())
                .ok_or_else(|| {
                    refuse(Class::NOTIFICATION_ENQUEUE_COMMIT_LOCAL_SPACE_ROW_MISSING)
                })?;
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_LOCAL_SPACE_NOTICE_FAILED;
            (space_id, reason, reason, notice_key, "local", timestamp)
        }
        ProductHomeNotificationDetails::AccountRecovery => {
            let notice_id = notification_id
                .strip_prefix("account-recovery:")
                .filter(|id| !id.trim().is_empty())
                .ok_or_else(|| {
                    refuse(Class::NOTIFICATION_ENQUEUE_COMMIT_ACCOUNT_RECOVERY_ROW_MISSING)
                })?;
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_ACCOUNT_RECOVERY_FAILED;
            (
                None,
                "account-recovered",
                "account-recovery",
                notice_id,
                "network",
                timestamp,
            )
        }
    };
    let invite = match details {
        ProductHomeNotificationDetails::Invite(invite) => Some(invite),
        _ => None,
    };
    let created_at = current_iso_timestamp().map_err(|cause| {
        diagnostics.record_runtime_local_failure(
            timestamp_class.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            cause,
            false,
        );
        refuse(timestamp_class)
    })?;
    Ok(Some(AccountNotification {
        notification_id: notification_id.to_string(),
        space_id: space_id.cloned(),
        reason: reason.to_string(),
        entity_kind: Some(entity_kind.to_string()),
        entity_id: Some(entity_id.to_string()),
        summary_json: serde_json::json!({
            "displaySpaceName": invite.and_then(|invite| invite.display_space_name.as_deref()),
            "memberName": invite.and_then(|invite| invite.member_name.as_deref()),
            "routePath": route_path,
            "title": title,
            "body": body,
        })
        .to_string(),
        notification_scope: scope.to_string(),
        read_at: None,
        created_at,
    }))
}
