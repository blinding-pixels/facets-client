use crate::{SpaceAuthorityState, SpaceDeviceState, StoredSpaceCapabilitySnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthorityClaimEpochMode {
    StrictCurrentEpoch,
    BoundedWithWeldedRevocationWalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuthorityClaimRequestedDevice<'a> {
    pub(crate) device_id: &'a str,
    pub(crate) device_binding_id: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorityClaimEpochRejection {
    AuthorityUnavailable,
    EpochRejected,
    RequestedDeviceRevoked,
}

pub(crate) fn validate_authority_claim_epoch(
    snapshot: &StoredSpaceCapabilitySnapshot,
    claimed_epoch: u64,
    requested_device: Option<AuthorityClaimRequestedDevice<'_>>,
    mode: AuthorityClaimEpochMode,
) -> Result<(), AuthorityClaimEpochRejection> {
    if snapshot.authority.authority_state != SpaceAuthorityState::Active {
        return Err(AuthorityClaimEpochRejection::AuthorityUnavailable);
    }
    let current_epoch = snapshot.authority.accepted_epoch;
    let epoch_is_actionable = claimed_epoch != 0
        && match mode {
            AuthorityClaimEpochMode::StrictCurrentEpoch => claimed_epoch == current_epoch,
            AuthorityClaimEpochMode::BoundedWithWeldedRevocationWalk => {
                claimed_epoch <= current_epoch
            }
        };
    if !epoch_is_actionable {
        return Err(AuthorityClaimEpochRejection::EpochRejected);
    }
    if requested_device.is_some_and(|requested_device| {
        snapshot.devices.iter().any(|device| {
            (device.device_id == requested_device.device_id
                || device.device_binding_id == requested_device.device_binding_id)
                && (device.device_state == SpaceDeviceState::Revoked
                    || device
                        .revoked_at_epoch
                        .is_some_and(|revoked_at_epoch| revoked_at_epoch <= current_epoch))
        })
    }) {
        return Err(AuthorityClaimEpochRejection::RequestedDeviceRevoked);
    }
    Ok(())
}
