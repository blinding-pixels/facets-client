use crate::validation::required_text_is_invalid;
use crate::StoreError;

use super::invite_admission::{
    InviteRelayPackageUploadFailure, InviteRelayPackageUploadKind, InviteRelayPackageUploadStatus,
    NewDeliveredInviteRelayMaterial, NewInviteRelayPackageUpload,
    StoredDeliveredInviteRelayMaterial, StoredInviteRelayPackageUpload,
};

pub(crate) fn validate_new_delivered_invite_relay_material(
    material: &NewDeliveredInviteRelayMaterial,
) -> Result<(), StoreError> {
    validate_delivered_invite_relay_material_fields(
        &material.invite_id,
        &material.recipient_claim_handle,
        &material.space_display_name,
        material.inviter_display_name.as_deref(),
        material.package_bytes.as_slice(),
        material.uploaded_at_unix_ms,
        material.consumed_at_unix_ms,
    )
}

pub(crate) fn validate_loaded_delivered_invite_relay_material(
    material: StoredDeliveredInviteRelayMaterial,
) -> Result<StoredDeliveredInviteRelayMaterial, StoreError> {
    validate_delivered_invite_relay_material_fields(
        &material.invite_id,
        &material.recipient_claim_handle,
        &material.space_display_name,
        material.inviter_display_name.as_deref(),
        material.package_bytes.as_slice(),
        material.uploaded_at_unix_ms,
        material.consumed_at_unix_ms,
    )?;
    if material.package_sha256 != facets_crypto::invite_package_sha256_hex(&material.package_bytes)
        || material.materialized_at_unix_ms == 0
        || material.updated_at_unix_ms == 0
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(material)
}

pub(crate) fn validate_new_invite_relay_package_upload(
    upload: &NewInviteRelayPackageUpload,
) -> Result<(), StoreError> {
    validate_invite_relay_package_upload_fields(
        &upload.upload_id,
        upload.package_kind,
        &upload.invite_id,
        upload.recipient_claim_handle.as_deref(),
        upload.inviter_display_name.as_deref(),
        upload.package_bytes.as_slice(),
        InviteRelayPackageUploadStatus::Pending,
        0,
        None,
        None,
        None,
        None,
    )
}

pub(crate) fn validate_loaded_invite_relay_package_upload(
    upload: StoredInviteRelayPackageUpload,
) -> Result<StoredInviteRelayPackageUpload, StoreError> {
    validate_invite_relay_package_upload_fields(
        &upload.upload_id,
        upload.package_kind,
        &upload.invite_id,
        upload.recipient_claim_handle.as_deref(),
        upload.inviter_display_name.as_deref(),
        upload.package_bytes.as_slice(),
        upload.status,
        upload.attempt_count,
        upload.next_retry_unix_ms,
        upload.last_error_class.as_deref(),
        upload.relay_claim_package_id,
        upload.accepted_at_unix_ms,
    )?;
    if upload.package_sha256 != facets_crypto::invite_package_sha256_hex(&upload.package_bytes)
        || upload.created_at_unix_ms == 0
        || upload.updated_at_unix_ms == 0
        || upload.updated_at_unix_ms < upload.created_at_unix_ms
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(upload)
}

pub(crate) fn validate_invite_relay_package_upload_failure(
    failure: &InviteRelayPackageUploadFailure,
    status: InviteRelayPackageUploadStatus,
) -> Result<(), StoreError> {
    if required_text_is_invalid(&failure.error_class) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    match status {
        InviteRelayPackageUploadStatus::FailedRetryable
            if failure.next_retry_unix_ms != Some(0) =>
        {
            Ok(())
        }
        InviteRelayPackageUploadStatus::FailedTerminal if failure.next_retry_unix_ms.is_none() => {
            Ok(())
        }
        _ => Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }),
    }
}

fn validate_delivered_invite_relay_material_fields(
    invite_id: &str,
    recipient_claim_handle: &str,
    space_display_name: &str,
    inviter_display_name: Option<&str>,
    package_bytes: &[u8],
    uploaded_at_unix_ms: u64,
    consumed_at_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    if required_text_is_invalid(invite_id)
        || invite_id.trim() != invite_id
        || required_text_is_invalid(recipient_claim_handle)
        || recipient_claim_handle.trim() != recipient_claim_handle
        || !facets_crypto::invite_space_display_name_is_valid(space_display_name)
        || inviter_display_name
            .is_some_and(|value| facets_crypto::MemberDisplayName::parse(value).is_err())
        || package_bytes.is_empty()
        || uploaded_at_unix_ms == 0
        || consumed_at_unix_ms == Some(0)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "validates each persisted upload column individually before the row is accepted"
)]
fn validate_invite_relay_package_upload_fields(
    upload_id: &str,
    package_kind: InviteRelayPackageUploadKind,
    invite_id: &str,
    recipient_claim_handle: Option<&str>,
    inviter_display_name: Option<&str>,
    package_bytes: &[u8],
    status: InviteRelayPackageUploadStatus,
    _attempt_count: u64,
    next_retry_unix_ms: Option<u64>,
    last_error_class: Option<&str>,
    relay_claim_package_id: Option<u64>,
    accepted_at_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    if required_text_is_invalid(upload_id)
        || upload_id.trim() != upload_id
        || required_text_is_invalid(invite_id)
        || invite_id.trim() != invite_id
        || package_bytes.is_empty()
        || next_retry_unix_ms == Some(0)
        || accepted_at_unix_ms == Some(0)
        || relay_claim_package_id == Some(0)
        || last_error_class.is_some_and(required_text_is_invalid)
        || inviter_display_name
            .is_some_and(|value| facets_crypto::MemberDisplayName::parse(value).is_err())
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    match package_upload_status_metadata(
        status,
        next_retry_unix_ms,
        last_error_class,
        relay_claim_package_id,
        accepted_at_unix_ms,
    ) {
        Ok(()) => {}
        Err(error) => return Err(error),
    }
    match (package_kind, recipient_claim_handle) {
        (
            InviteRelayPackageUploadKind::Envelope
            | InviteRelayPackageUploadKind::AdmissionRejection,
            Some(handle),
        ) if !required_text_is_invalid(handle) && handle.trim() == handle => Ok(()),
        (InviteRelayPackageUploadKind::Claim, None) => Ok(()),
        (InviteRelayPackageUploadKind::DeviceAdmissionRequest, None) => Ok(()),
        (InviteRelayPackageUploadKind::OpenInviteSeatRelease, None) => Ok(()),
        _ => Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }),
    }
}

fn package_upload_status_metadata(
    status: InviteRelayPackageUploadStatus,
    next_retry_unix_ms: Option<u64>,
    last_error_class: Option<&str>,
    relay_claim_package_id: Option<u64>,
    accepted_at_unix_ms: Option<u64>,
) -> Result<(), StoreError> {
    match status {
        InviteRelayPackageUploadStatus::Pending | InviteRelayPackageUploadStatus::Publishing
            if next_retry_unix_ms.is_none()
                && last_error_class.is_none()
                && relay_claim_package_id.is_none()
                && accepted_at_unix_ms.is_none() =>
        {
            Ok(())
        }
        InviteRelayPackageUploadStatus::Accepted
            if next_retry_unix_ms.is_none()
                && last_error_class.is_none()
                && accepted_at_unix_ms.is_some() =>
        {
            Ok(())
        }
        InviteRelayPackageUploadStatus::FailedRetryable
            if last_error_class.is_some()
                && relay_claim_package_id.is_none()
                && accepted_at_unix_ms.is_none() =>
        {
            Ok(())
        }
        InviteRelayPackageUploadStatus::AwaitingRecipient
            if next_retry_unix_ms.is_some()
                && last_error_class.is_none()
                && relay_claim_package_id.is_none()
                && accepted_at_unix_ms.is_none() =>
        {
            Ok(())
        }
        InviteRelayPackageUploadStatus::FailedTerminal
            if next_retry_unix_ms.is_none()
                && last_error_class.is_some()
                && relay_claim_package_id.is_none()
                && accepted_at_unix_ms.is_none() =>
        {
            Ok(())
        }
        _ => Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }),
    }
}
