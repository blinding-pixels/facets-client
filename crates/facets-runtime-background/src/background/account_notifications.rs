use facets_store::AccountNotification;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use super::BackgroundDenial;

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
    notice: &crate::Notice,
) -> Result<Option<AccountNotification>, BackgroundDenial> {
    use crate::{InviteNotice, MemberNotice, Notice, RuntimeDiagnosticErrorClass as Class};
    let refuse = |class: Class| {
        diagnostics.record_runtime_local_failure(
            class.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            class,
            false,
        );
        BackgroundDenial::Unavailable
    };
    let local = |reason: &'static str| {
        let notice_key = notification_id
            .strip_prefix(reason)
            .and_then(|rest| rest.strip_prefix(':'))
            .filter(|key| space_id.is_some() && !key.trim().is_empty())
            .ok_or_else(|| refuse(Class::NOTIFICATION_ENQUEUE_COMMIT_LOCAL_SPACE_ROW_MISSING))?;
        let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_LOCAL_SPACE_NOTICE_FAILED;
        Ok((space_id, reason, reason, notice_key, "local", timestamp))
    };
    let (space_id, reason, entity_kind, entity_id, scope, timestamp_class) = match notice {
        Notice::Invite(InviteNotice::NotSent { .. }) => local("space-invite-not-sent")?,
        Notice::Member(MemberNotice::RemovalStuck) => local("membership-removal-stuck")?,
        Notice::FileDeleted { .. } => local("file-deleted-before-attach")?,
        Notice::SyncConflict => local("sync-conflicting-carrier")?,
        Notice::AlertNotApplied { .. } | Notice::Unread => return Ok(None),
        Notice::Invite(_) | Notice::Member(MemberNotice::Joined { .. }) => {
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
        Notice::Member(MemberNotice::ChangeNotApplied { action_id, .. }) => {
            if space_id.is_none() || action_id.trim().is_empty() {
                return Err(refuse(
                    Class::NOTIFICATION_ENQUEUE_COMMIT_MEMBERSHIP_RETRY_ROW_MISSING,
                ));
            }
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_MEMBERSHIP_RETRY_FAILED;
            (
                space_id,
                "membership-action-not-applied",
                "membership-retry",
                action_id.as_str(),
                "network",
                timestamp,
            )
        }
        Notice::Activity(crate::Activity { item, item_id, .. }) => {
            let timestamp = Class::NOTIFICATION_TIMESTAMP_HOME_LOCAL_SPACE_NOTICE_FAILED;
            (
                space_id,
                "teammate-activity",
                item.surface(),
                item_id.as_str(),
                "network",
                timestamp,
            )
        }
        Notice::AccountRecovered => {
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
    let (display_space_name, member_name) = match notice {
        Notice::Invite(InviteNotice::Received { inviter, space }) => {
            (space.as_deref(), inviter.as_deref())
        }
        Notice::Invite(InviteNotice::Accepted { space } | InviteNotice::SpaceClosed { space }) => {
            (Some(space.as_str()), None)
        }
        Notice::Member(MemberNotice::Joined { member, space }) => {
            (Some(space.as_str()), Some(member.as_str()))
        }
        Notice::Activity(activity) => (Some(activity.space.as_str()), activity.author.as_deref()),
        _ => (None, None),
    };
    let (title, body) = notice.bell();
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
            "displaySpaceName": display_space_name,
            "memberName": member_name,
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
