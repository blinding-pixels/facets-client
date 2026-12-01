use super::invite_mapping::{pending_space_invite_dto, processing_space_invite_dto};
use super::{
    error_from_runtime_store, DeliveredInviteDiscoveryDto, DeliveredInviteDiscoveryPackageDto,
    DeliveredInviteDiscoveryPackageStateDto, DeliveredInviteDiscoveryStatusDto, FacetsRuntime,
    OpaqueStoreErrorDto, QueryPendingSpaceInvitesRequestDto, QueryPendingSpaceInvitesResponseDto,
    QuerySpaceDetailRequestDto, QuerySpacesReadModelResponseDto, RuntimeCommandStatus,
    SpaceAdmissionBlockedReasonDto, SpaceAdmissionStateDto, SpaceBillingFreezeReasonDto,
    SpaceBillingManagementUnavailableReasonDto, SpaceBillingNoticeDto, SpaceBillingStateDto,
    SpaceDetailReadModelDto, SpaceInviteDeliveryDto, SpaceInviteRoleDto, SpaceMembershipRoleDto,
    SpaceMembershipStatusDto, SpaceStandingDto, SpaceToneDto, SpacesReadModelAdmissionStatusDto,
    SpacesReadModelBillingStatusDto, SpacesReadModelInvitePolicyDto,
    SpacesReadModelLifecycleStatusDto, SpacesReadModelMemberDto, SpacesReadModelOpenInviteDto,
    SpacesReadModelProjectDto, SpacesReadModelSpaceDto,
};
use crate::HostRefusalReason;

pub fn query_spaces_read_model(
    runtime: &FacetsRuntime,
) -> Result<QuerySpacesReadModelResponseDto, OpaqueStoreErrorDto> {
    let snapshot = runtime
        .spaces_read_model()
        .load_spaces_read_model()
        .map_err(|error| error_from_runtime_store(runtime, error))?;
    Ok(QuerySpacesReadModelResponseDto {
        spaces: snapshot
            .spaces
            .into_iter()
            .map(space_dto)
            .collect::<Result<_, _>>()?,
        projects: snapshot.projects.into_iter().map(project_dto).collect(),
        invite_policies: snapshot
            .invite_policies
            .into_iter()
            .map(|policy| invite_policy_dto(runtime, policy))
            .collect::<Result<_, _>>()?,
    })
}

pub fn query_space_detail(
    runtime: &FacetsRuntime,
    request: QuerySpaceDetailRequestDto,
) -> Result<SpaceDetailReadModelDto, OpaqueStoreErrorDto> {
    let detail = runtime
        .spaces_read_model()
        .load_space_detail(&request.space_id)
        .map_err(|error| error_from_runtime_store(runtime, error))?;
    Ok(SpaceDetailReadModelDto {
        space: space_dto(detail.space)?,
        projects: detail.projects.into_iter().map(project_dto).collect(),
        invite_policy: detail
            .invite_policy
            .map(|policy| invite_policy_dto(runtime, policy))
            .transpose()?,
        members: detail
            .members
            .into_iter()
            .map(member_dto)
            .collect::<Result<_, _>>()?,
        open_invites: detail
            .open_invites
            .into_iter()
            .map(open_invite_dto)
            .collect::<Result<_, _>>()?,
    })
}

fn space_dto(
    space: facets_runtime::SpacesReadModelSpace,
) -> Result<SpacesReadModelSpaceDto, OpaqueStoreErrorDto> {
    let membership_role = membership_role_from_runtime(&space.membership_role)?;
    let membership_status = membership_status_from_runtime(&space.membership_status)?;
    let cloud_cleanup_status = space
        .cloud_cleanup_status
        .map(|status| match status {
            "in-progress" => Ok(super::types::CloudCleanupStatusDto::InProgress),
            "done" => Ok(super::types::CloudCleanupStatusDto::Done),
            "needs-attention" => Ok(super::types::CloudCleanupStatusDto::NeedsAttention),
            _ => Err(invalid_spaces_read_model_value()),
        })
        .transpose()?;
    let billing_state = billing_state_from_runtime(&space.billing_status.state)?;
    let can_manage_billing = space.billing_status.can_manage_billing;
    Ok(SpacesReadModelSpaceDto {
        space_id: space.space_id,
        name: space.name,
        color_tone: space_tone_from_runtime(&space.color_tone)?,
        membership_role,
        membership_status,
        standing: space_standing(
            membership_status,
            cloud_cleanup_status,
            billing_state,
            membership_role,
        ),
        cloud_cleanup_status,
        can_delete: space.can_delete,
        can_publish: space.can_publish,
        billing_status: SpacesReadModelBillingStatusDto {
            state: billing_state,
            freeze_reason: space
                .billing_status
                .freeze_reason
                .as_deref()
                .map(billing_freeze_reason_from_runtime)
                .transpose()?,
            can_manage_billing,
            management_unavailable_reason: space
                .billing_status
                .management_unavailable_reason
                .map(billing_management_unavailable_reason),
            notice: billing_notice(billing_state, can_manage_billing),
        },
        lifecycle_status: SpacesReadModelLifecycleStatusDto {
            admission: space
                .lifecycle_status
                .admission
                .map(|status| {
                    Ok(SpacesReadModelAdmissionStatusDto {
                        state: admission_state_from_runtime(status.state.as_str())?,
                        reason: admission_reason_from_runtime(status.reason.as_str())?,
                        updated_at_unix_ms: status.updated_at_unix_ms,
                    })
                })
                .transpose()?,
            document_install: space.lifecycle_status.document_install.map(|install| {
                super::types::SpacesReadModelDocumentInstallStatusDto {
                    admission_epoch: install.admission_epoch,
                    installed_document_count: install.installed_document_count,
                    total_document_count: install.total_document_count,
                }
            }),
        },
    })
}

fn project_dto(project: facets_runtime::SpacesReadModelProject) -> SpacesReadModelProjectDto {
    SpacesReadModelProjectDto {
        space_id: project.space_id,
        source_project_id: project.source_project_id,
        name: project.name,
        visible_order: project.visible_order,
        is_pinned: project.is_pinned,
        is_accessible: project.is_accessible,
    }
}

fn member_dto(
    member: facets_runtime::SpacesReadModelMember,
) -> Result<SpacesReadModelMemberDto, OpaqueStoreErrorDto> {
    Ok(SpacesReadModelMemberDto {
        space_id: member.space_id,
        member_id: member.member_id,
        name: member.name,
        email: member.email,
        picture_data_url: member.picture_data_url,
        role: membership_role_from_runtime(&member.role)?,
        can_remove: member.can_remove,
        verified: member.verified,
        identity_unconfirmed: member.identity_unconfirmed,
        can_verify: member.can_verify,
    })
}

fn open_invite_dto(
    invite: facets_runtime::SpacesReadModelOpenInvite,
) -> Result<SpacesReadModelOpenInviteDto, OpaqueStoreErrorDto> {
    Ok(SpacesReadModelOpenInviteDto {
        space_id: invite.space_id,
        invite_id: invite.invite_id,
        email: invite.email,
        role: membership_role_from_runtime(&invite.role)?,
        expires_at_unix_ms: invite.expires_at_unix_ms,
        delivery: match invite.delivery {
            facets_runtime::SpaceInviteDelivery::WaitingForConnection => {
                SpaceInviteDeliveryDto::WaitingForConnection
            }
            facets_runtime::SpaceInviteDelivery::Sending => SpaceInviteDeliveryDto::Sending,
            facets_runtime::SpaceInviteDelivery::SpaceFull => SpaceInviteDeliveryDto::SpaceFull,
            facets_runtime::SpaceInviteDelivery::BillingBlocked => {
                SpaceInviteDeliveryDto::BillingBlocked
            }
            facets_runtime::SpaceInviteDelivery::Sent => SpaceInviteDeliveryDto::Sent,
        },
    })
}

fn invite_policy_dto(
    runtime: &FacetsRuntime,
    policy: facets_runtime::SpacesReadModelInvitePolicy,
) -> Result<SpacesReadModelInvitePolicyDto, OpaqueStoreErrorDto> {
    Ok(SpacesReadModelInvitePolicyDto {
        space_id: policy.space_id,
        can_invite: policy.can_invite,
        default_role: invite_role_from_runtime(&policy.default_role)?,
        available_roles: policy
            .available_roles
            .iter()
            .map(|role| invite_role_from_runtime(role))
            .collect::<Result<Vec<_>, OpaqueStoreErrorDto>>()?,
        unavailable_reason: policy.unavailable_reason.as_ref().map(|refusal| {
            crate::errors::sync_gate_refusal_space_authority_refusal(runtime, refusal).reason()
        }),
        helper_text: policy.helper_text,
    })
}

pub fn query_pending_space_invites(
    runtime: &FacetsRuntime,
    _request: QueryPendingSpaceInvitesRequestDto,
) -> Result<QueryPendingSpaceInvitesResponseDto, OpaqueStoreErrorDto> {
    let response = runtime
        .spaces_read_model()
        .load_pending_space_invites()
        .map_err(|error| error_from_runtime_store(runtime, error))?;
    Ok(QueryPendingSpaceInvitesResponseDto {
        invites: response
            .invites
            .into_iter()
            .map(pending_space_invite_dto)
            .collect::<Result<Vec<_>, OpaqueStoreErrorDto>>()?,
        processing: response
            .processing
            .into_iter()
            .map(processing_space_invite_dto)
            .collect::<Result<Vec<_>, OpaqueStoreErrorDto>>()?,
        verification_unavailable_reason: response.identity_assertion_publication.and_then(
            |status| match status {
                facets_store::IdentityAssertionPublicationStatus::Pending => {
                    Some(crate::InviteVerificationUnavailableReasonDto::Pending)
                }
                facets_store::IdentityAssertionPublicationStatus::Failed => {
                    Some(crate::InviteVerificationUnavailableReasonDto::Failed)
                }
                facets_store::IdentityAssertionPublicationStatus::Published => None,
            },
        ),
        discovery: response
            .delivered_invite_discovery
            .map(delivered_invite_discovery_dto),
    })
}

fn invalid_spaces_read_model_value() -> OpaqueStoreErrorDto {
    crate::errors::opaque_store_host_fault(
        facets_runtime::RuntimeDiagnosticErrorClass::READ_MODEL_UNAVAILABLE,
    )
}

pub(super) fn membership_role_from_runtime(
    value: &str,
) -> Result<SpaceMembershipRoleDto, OpaqueStoreErrorDto> {
    match value {
        "owner" => Ok(SpaceMembershipRoleDto::Owner),
        "admin" => Ok(SpaceMembershipRoleDto::Admin),
        "member" => Ok(SpaceMembershipRoleDto::Member),
        "viewer" => Ok(SpaceMembershipRoleDto::Viewer),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn membership_status_from_runtime(
    status: &str,
) -> Result<SpaceMembershipStatusDto, OpaqueStoreErrorDto> {
    match status {
        "active" => Ok(SpaceMembershipStatusDto::Active),
        "joining" => Ok(SpaceMembershipStatusDto::Joining),
        "removed" => Ok(SpaceMembershipStatusDto::Removed),
        "closed" => Ok(SpaceMembershipStatusDto::Closed),
        "device-revoked" => Ok(SpaceMembershipStatusDto::DeviceRevoked),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

pub(super) fn invite_role_from_runtime(
    value: &str,
) -> Result<SpaceInviteRoleDto, OpaqueStoreErrorDto> {
    match value {
        "admin" => Ok(SpaceInviteRoleDto::Admin),
        "member" => Ok(SpaceInviteRoleDto::Member),
        "viewer" => Ok(SpaceInviteRoleDto::Viewer),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn space_tone_from_runtime(value: &str) -> Result<SpaceToneDto, OpaqueStoreErrorDto> {
    match value {
        "primary" => Ok(SpaceToneDto::Primary),
        "blue" => Ok(SpaceToneDto::Blue),
        "green" => Ok(SpaceToneDto::Green),
        "muted" => Ok(SpaceToneDto::Muted),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn billing_state_from_runtime(value: &str) -> Result<SpaceBillingStateDto, OpaqueStoreErrorDto> {
    match value {
        "active" => Ok(SpaceBillingStateDto::Active),
        "frozen" => Ok(SpaceBillingStateDto::Frozen),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn billing_freeze_reason_from_runtime(
    value: &str,
) -> Result<SpaceBillingFreezeReasonDto, OpaqueStoreErrorDto> {
    match value {
        "seat-overage" => Ok(SpaceBillingFreezeReasonDto::SeatOverage),
        "storage-overage" => Ok(SpaceBillingFreezeReasonDto::StorageOverage),
        "subscription-lapsed" => Ok(SpaceBillingFreezeReasonDto::SubscriptionLapsed),
        "entitlement-expired" => Ok(SpaceBillingFreezeReasonDto::EntitlementExpired),
        "entitlement-unavailable" => Ok(SpaceBillingFreezeReasonDto::EntitlementUnavailable),
        "entitlement-pending" => Ok(SpaceBillingFreezeReasonDto::EntitlementPending),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn delivered_invite_discovery_dto(
    snapshot: facets_runtime::DeliveredInviteDiscoverySnapshot,
) -> DeliveredInviteDiscoveryDto {
    DeliveredInviteDiscoveryDto {
        attempted_at_unix_ms: snapshot.attempted_at_unix_ms,
        status: match snapshot.status {
            RuntimeCommandStatus::Applied => DeliveredInviteDiscoveryStatusDto::Applied,
            RuntimeCommandStatus::Unavailable => DeliveredInviteDiscoveryStatusDto::Unavailable,
        },
        unavailable_reason: snapshot
            .unavailable_reason
            .and_then(delivered_invite_discovery_reason),
        relay_package_count: snapshot.relay_package_count,
        materialized_invite_count: snapshot.materialized_invite_count,
        packages: snapshot
            .packages
            .into_iter()
            .map(delivered_invite_discovery_package_dto)
            .collect(),
    }
}

fn delivered_invite_discovery_package_dto(
    package: facets_runtime::DeliveredInviteDiscoveryPackageSnapshot,
) -> DeliveredInviteDiscoveryPackageDto {
    DeliveredInviteDiscoveryPackageDto {
        envelope_id: package.envelope_id,
        recipient_claim_handle: package.recipient_claim_handle,
        state: match package.state {
            facets_runtime::DeliveredInviteDiscoveryPackageState::Materialized => {
                DeliveredInviteDiscoveryPackageStateDto::Materialized
            }
            facets_runtime::DeliveredInviteDiscoveryPackageState::AlreadyMaterialized => {
                DeliveredInviteDiscoveryPackageStateDto::AlreadyMaterialized
            }
            facets_runtime::DeliveredInviteDiscoveryPackageState::MaterializationFailed => {
                DeliveredInviteDiscoveryPackageStateDto::MaterializationFailed
            }
        },
        reason: package.reason.and_then(delivered_invite_discovery_reason),
    }
}

fn delivered_invite_discovery_reason(
    reason: &str,
) -> Option<crate::DeliveredInviteDiscoveryUnavailableReasonDto> {
    let aliases = [
        ("account-binding-required", "account-link-required"),
        ("delivered-invite-store-unavailable", "store-unavailable"),
        (
            "inviter-identity-assertion-store-unavailable",
            "store-unavailable",
        ),
        ("trust-pin-store-unavailable", "store-unavailable"),
    ];
    let canonical = aliases
        .iter()
        .find(|(alias, _)| *alias == reason)
        .map_or(reason, |(_, canonical)| *canonical);
    crate::DeliveredInviteDiscoveryUnavailableReasonDto::from_str(canonical)
}

fn admission_state_from_runtime(
    value: &str,
) -> Result<SpaceAdmissionStateDto, OpaqueStoreErrorDto> {
    match value {
        "blocked" => Ok(SpaceAdmissionStateDto::Blocked),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn admission_reason_from_runtime(
    value: &str,
) -> Result<SpaceAdmissionBlockedReasonDto, OpaqueStoreErrorDto> {
    match value {
        "member-limit-exceeded" => Ok(SpaceAdmissionBlockedReasonDto::MemberLimitExceeded),
        "seat-overage" => Ok(SpaceAdmissionBlockedReasonDto::SeatOverage),
        "subscription-lapsed" => Ok(SpaceAdmissionBlockedReasonDto::SubscriptionLapsed),
        "entitlement-expired" => Ok(SpaceAdmissionBlockedReasonDto::EntitlementExpired),
        "entitlement-unavailable" => Ok(SpaceAdmissionBlockedReasonDto::EntitlementUnavailable),
        _ => Err(invalid_spaces_read_model_value()),
    }
}

fn billing_management_unavailable_reason(
    reason: facets_runtime::SpaceBillingManagementUnavailable,
) -> SpaceBillingManagementUnavailableReasonDto {
    match reason {
        facets_runtime::SpaceBillingManagementUnavailable::OwnerAuthorityRequired => {
            SpaceBillingManagementUnavailableReasonDto::OwnerAuthorityRequired
        }
    }
}

fn space_standing(
    membership_status: SpaceMembershipStatusDto,
    cloud_cleanup_status: Option<super::types::CloudCleanupStatusDto>,
    billing_state: SpaceBillingStateDto,
    membership_role: SpaceMembershipRoleDto,
) -> SpaceStandingDto {
    match membership_status {
        SpaceMembershipStatusDto::Closed
            if cloud_cleanup_status == Some(super::types::CloudCleanupStatusDto::InProgress) =>
        {
            SpaceStandingDto::CleaningUp
        }
        SpaceMembershipStatusDto::Closed => SpaceStandingDto::Closed,
        SpaceMembershipStatusDto::Joining => SpaceStandingDto::Joining,
        SpaceMembershipStatusDto::Removed => SpaceStandingDto::Removed,
        SpaceMembershipStatusDto::DeviceRevoked => SpaceStandingDto::DeviceRevoked,
        SpaceMembershipStatusDto::Active if billing_state == SpaceBillingStateDto::Frozen => {
            SpaceStandingDto::Frozen
        }
        SpaceMembershipStatusDto::Active if membership_role == SpaceMembershipRoleDto::Viewer => {
            SpaceStandingDto::ViewOnly
        }
        SpaceMembershipStatusDto::Active => SpaceStandingDto::Active,
    }
}

fn billing_notice(
    state: SpaceBillingStateDto,
    can_manage_billing: bool,
) -> Option<SpaceBillingNoticeDto> {
    match (state, can_manage_billing) {
        (SpaceBillingStateDto::Frozen, true) => Some(SpaceBillingNoticeDto::FrozenManage),
        (SpaceBillingStateDto::Frozen, false) => Some(SpaceBillingNoticeDto::FrozenAskOwner),
        (SpaceBillingStateDto::Active, true) => Some(SpaceBillingNoticeDto::Manage),
        (SpaceBillingStateDto::Active, false) => None,
    }
}
