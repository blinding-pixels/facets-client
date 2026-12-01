use crate::validation::required_text_is_invalid;
use crate::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1,
    validate_device_authority_grant_history, DeviceAuthorityGrantView, SpaceRole, StoreError,
    SyncDeviceAuthority, SyncDeviceState, SyncMemberState, SyncParticipantAuthority,
    SyncParticipantPublishAuthority, SyncParticipantRoleAssignment, SyncStreamAuthorityState,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceAuthorityState {
    Active,
    Paused,
    Revoked,
    Closed,
    Denied,
    Unavailable,
}

impl SpaceAuthorityState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Revoked => "revoked",
            Self::Closed => "closed",
            Self::Denied => "denied",
            Self::Unavailable => "unavailable",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "revoked" => Ok(Self::Revoked),
            "closed" => Ok(Self::Closed),
            "denied" => Ok(Self::Denied),
            "unavailable" => Ok(Self::Unavailable),
            _ => Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceMembershipState {
    Active,
    Revoked,
}

impl SpaceMembershipState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Revoked => "revoked",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "revoked" => Ok(Self::Revoked),
            _ => Err(StoreError::InvalidSpaceMembershipState),
        }
    }
}

pub(crate) fn space_role_from_str(value: &str) -> Result<SpaceRole, StoreError> {
    SpaceRole::from_label(value).ok_or(StoreError::InvalidSpaceRole)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceDeviceState {
    Active,
    Revoked,
}

impl SpaceDeviceState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Revoked => "revoked",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "revoked" => Ok(Self::Revoked),
            _ => Err(StoreError::InvalidSpaceDeviceState),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub authority_state: SpaceAuthorityState,
    pub current_epoch: u64,
    pub accepted_epoch: u64,
    pub sync_scope_id: facets_sync::ScopeId,
    pub sync_stream_id: String,
    pub last_authority_event_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub authority_state: SpaceAuthorityState,
    pub current_epoch: u64,
    pub accepted_epoch: u64,
    pub sync_scope_id: facets_sync::ScopeId,
    pub sync_stream_id: String,
    pub last_authority_event_id: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceMemberAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub account_subject: String,
    pub role: SpaceRole,
    pub membership_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceMemberAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub account_subject: String,
    pub role: SpaceRole,
    pub membership_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
    pub pre_admitted_until_unix_ms: Option<u64>,
    pub accepted_at_unix_ms: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub pre_admitted_invited_email: Option<String>,
}

impl StoredSpaceMemberAuthorityRecord {
    pub fn awaits_acceptance(&self) -> bool {
        self.membership_state == SpaceMembershipState::Active
            && self.revoked_at_epoch.is_none()
            && self.accepted_at_unix_ms.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceDeviceAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub device_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub device_state: SpaceDeviceState,
    pub admitted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceDeviceAuthorityRecord {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub device_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub device_state: SpaceDeviceState,
    pub admitted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceCapabilitySnapshot {
    pub authority: StoredSpaceAuthorityRecord,
    pub members: Vec<StoredSpaceMemberAuthorityRecord>,
    pub devices: Vec<StoredSpaceDeviceAuthorityRecord>,
}

impl StoredSpaceCapabilitySnapshot {
    pub fn device_holds_a_seat(&self, account_subject: &str, device_binding_id: &str) -> bool {
        self.members.iter().any(|member| {
            member.account_subject == account_subject
                && member.membership_state == SpaceMembershipState::Active
        }) && self.devices.iter().any(|device| {
            device.device_binding_id == device_binding_id
                && device.device_state == SpaceDeviceState::Active
        })
    }

    pub(crate) fn validate_invariants(&self) -> Result<(), StoreError> {
        if required_text_is_invalid(&self.authority.space_id)
            || required_text_is_invalid(&self.authority.sync_scope_id)
            || required_text_is_invalid(&self.authority.sync_stream_id)
            || self.authority.current_epoch == 0
            || self.authority.accepted_epoch == 0
            || self.authority.current_epoch < self.authority.accepted_epoch
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
        if self
            .authority
            .last_authority_event_id
            .as_ref()
            .is_some_and(|event_id| required_text_is_invalid(event_id))
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }

        let mut members = BTreeMap::new();
        for member in &self.members {
            if member.space_id != self.authority.space_id {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            if member.granted_at_epoch > self.authority.current_epoch
                || member
                    .publish_denied_at_epoch
                    .is_some_and(|denied_at_epoch| denied_at_epoch > self.authority.current_epoch)
                || member
                    .revoked_at_epoch
                    .is_some_and(|revoked_at_epoch| revoked_at_epoch > self.authority.current_epoch)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            if required_text_is_invalid(&member.participant_id)
                || required_text_is_invalid(&member.account_subject)
                || member.granted_at_epoch == 0
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            match member.membership_state {
                SpaceMembershipState::Active if member.revoked_at_epoch.is_some() => {
                    return Err(StoreError::InvalidSpaceAuthorityState {
                        cause: crate::StoreSpaceAuthorityCause::Direct,
                    });
                }
                SpaceMembershipState::Revoked => {
                    let Some(revoked_at_epoch) = member.revoked_at_epoch else {
                        return Err(StoreError::InvalidSpaceAuthorityState {
                            cause: crate::StoreSpaceAuthorityCause::Direct,
                        });
                    };
                    if revoked_at_epoch < member.granted_at_epoch {
                        return Err(StoreError::InvalidSpaceAuthorityState {
                            cause: crate::StoreSpaceAuthorityCause::Direct,
                        });
                    }
                }
                SpaceMembershipState::Active => {}
            }
            if !space_member_publish_denial_is_valid(
                member.role,
                member.granted_at_epoch,
                member.publish_denied_at_epoch,
                member.revoked_at_epoch,
            ) {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            if members
                .insert(member.participant_id.as_str(), member)
                .is_some()
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
        }

        for device in &self.devices {
            if device.space_id != self.authority.space_id {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            if device.admitted_at_epoch > self.authority.current_epoch
                || device
                    .revoked_at_epoch
                    .is_some_and(|revoked_at_epoch| revoked_at_epoch > self.authority.current_epoch)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            if required_text_is_invalid(&device.device_id)
                || required_text_is_invalid(&device.participant_id)
                || required_text_is_invalid(&device.account_subject)
                || required_text_is_invalid(&device.device_binding_id)
                || device.signing_public_key.is_empty()
                || device.admitted_at_epoch == 0
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            let Some(member) = members.get(device.participant_id.as_str()) else {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            };
            if member.account_subject != device.account_subject
                || member.granted_at_epoch > device.admitted_at_epoch
                || member
                    .revoked_at_epoch
                    .is_some_and(|revoked_at_epoch| revoked_at_epoch <= device.admitted_at_epoch)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
            match device.device_state {
                SpaceDeviceState::Active if device.revoked_at_epoch.is_some() => {
                    return Err(StoreError::InvalidSpaceAuthorityState {
                        cause: crate::StoreSpaceAuthorityCause::Direct,
                    });
                }
                SpaceDeviceState::Revoked => {
                    let Some(revoked_at_epoch) = device.revoked_at_epoch else {
                        return Err(StoreError::InvalidSpaceAuthorityState {
                            cause: crate::StoreSpaceAuthorityCause::Direct,
                        });
                    };
                    if revoked_at_epoch < device.admitted_at_epoch {
                        return Err(StoreError::InvalidSpaceAuthorityState {
                            cause: crate::StoreSpaceAuthorityCause::Direct,
                        });
                    }
                }
                SpaceDeviceState::Active => {}
            }
        }
        validate_device_authority_grant_history(self.devices.iter().map(|device| {
            DeviceAuthorityGrantView {
                participant_id: &device.participant_id,
                account_subject: &device.account_subject,
                device_id: &device.device_id,
                device_binding_id: &device.device_binding_id,
                signing_public_key: &device.signing_public_key,
                granted_at_epoch: device.admitted_at_epoch,
                revoked_at_epoch: device.revoked_at_epoch,
            }
        }))
        .map_err(|error| StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::DeviceGrantHistory(Box::new(error)),
        })?;

        Ok(())
    }

    pub fn project_sync_authority_state(&self) -> Result<SyncStreamAuthorityState, StoreError> {
        self.validate_invariants()?;
        if !matches!(
            self.authority.authority_state,
            SpaceAuthorityState::Active | SpaceAuthorityState::Closed
        ) || (self.authority.authority_state == SpaceAuthorityState::Closed
            && (self.members.iter().any(|member| {
                member.membership_state != SpaceMembershipState::Revoked
                    || member
                        .revoked_at_epoch
                        .is_none_or(|epoch| epoch > self.authority.accepted_epoch)
            }) || self.devices.iter().any(|device| {
                device.device_state != SpaceDeviceState::Revoked
                    || device
                        .revoked_at_epoch
                        .is_none_or(|epoch| epoch > self.authority.accepted_epoch)
            })))
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }

        let accepted_epoch = self.authority.accepted_epoch;
        let participants = self
            .members
            .iter()
            .filter(|member| member.granted_at_epoch <= accepted_epoch)
            .map(|member| {
                let removed_at_epoch = member
                    .revoked_at_epoch
                    .filter(|revoked_at_epoch| *revoked_at_epoch <= accepted_epoch);
                let publish_denied_at_epoch =
                    projected_publish_denied_at_epoch(member, accepted_epoch);

                SyncParticipantAuthority {
                    participant_id: member.participant_id.clone(),
                    account_subject: member.account_subject.clone(),
                    account_binding_public_key: Vec::new(),
                    profile_key: Vec::new(),
                    role: member.role,
                    role_history: vec![SyncParticipantRoleAssignment {
                        role: member.role,
                        effective_at_epoch: member.granted_at_epoch,
                    }],
                    member_state: if removed_at_epoch.is_some() {
                        SyncMemberState::Removed
                    } else {
                        SyncMemberState::Active
                    },
                    granted_at_epoch: member.granted_at_epoch,
                    publish_authority: if projected_publish_allowed(member, accepted_epoch) {
                        SyncParticipantPublishAuthority::Allowed
                    } else {
                        SyncParticipantPublishAuthority::Denied
                    },
                    publish_denied_at_epoch,
                    removed_at_epoch,
                }
            })
            .collect::<Vec<_>>();
        let participant_removed_epochs = participants
            .iter()
            .map(|participant| {
                (
                    participant.participant_id.clone(),
                    participant.removed_at_epoch,
                )
            })
            .collect::<BTreeMap<_, _>>();

        let mut authority = SyncStreamAuthorityState {
            space_id: self.authority.space_id.clone(),
            scope_id: self.authority.sync_scope_id.clone(),
            stream_id: self.authority.sync_stream_id.clone(),
            accepted_epoch,
            authority_frontier_id: String::new(),
            frontier_epoch: accepted_epoch,
            participants,
            devices: self
                .devices
                .iter()
                .filter(|device| {
                    device.admitted_at_epoch <= accepted_epoch
                        && participant_removed_epochs.contains_key(&device.participant_id)
                })
                .map(|device| {
                    let device_revoked_at_epoch = device
                        .revoked_at_epoch
                        .filter(|revoked_at_epoch| *revoked_at_epoch <= accepted_epoch)
                        .or_else(|| {
                            participant_removed_epochs
                                .get(&device.participant_id)
                                .and_then(|removed_at_epoch| *removed_at_epoch)
                        });
                    SyncDeviceAuthority {
                        device_id: device.device_id.clone(),
                        device_binding_id: device.device_binding_id.clone(),
                        participant_id: device.participant_id.clone(),
                        signing_public_key: device.signing_public_key.clone(),
                        device_state: if device_revoked_at_epoch.is_some() {
                            SyncDeviceState::Revoked
                        } else {
                            SyncDeviceState::Active
                        },
                        granted_at_epoch: device.admitted_at_epoch,
                        revoked_at_epoch: device_revoked_at_epoch,
                    }
                })
                .collect(),
        };
        authority.authority_frontier_id = compute_authority_frontier_id_v1(
            &canonical_frontier_metadata_v1(&authority, authority.accepted_epoch)?,
        )?;

        Ok(authority)
    }
}

fn projected_publish_denied_at_epoch(
    member: &StoredSpaceMemberAuthorityRecord,
    accepted_epoch: u64,
) -> Option<u64> {
    member
        .publish_denied_at_epoch
        .filter(|denied_at_epoch| *denied_at_epoch <= accepted_epoch)
}

fn projected_publish_allowed(
    member: &StoredSpaceMemberAuthorityRecord,
    accepted_epoch: u64,
) -> bool {
    projected_publish_denied_at_epoch(member, accepted_epoch).is_none()
}

pub(crate) fn space_member_publish_denial_is_valid(
    role: SpaceRole,
    granted_at_epoch: u64,
    publish_denied_at_epoch: Option<u64>,
    revoked_at_epoch: Option<u64>,
) -> bool {
    if publish_denied_at_epoch.is_some_and(|denied_at_epoch| denied_at_epoch < granted_at_epoch) {
        return false;
    }
    if publish_denied_at_epoch
        .zip(revoked_at_epoch)
        .is_some_and(|(denied_at_epoch, revoked_at_epoch)| denied_at_epoch > revoked_at_epoch)
    {
        return false;
    }

    role.may_publish() == publish_denied_at_epoch.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_invalid_space_authority_component_parsing_is_specific() {
        assert_eq!(
            SpaceMembershipState::from_str("bogus"),
            Err(StoreError::InvalidSpaceMembershipState)
        );
        assert_eq!(
            space_role_from_str("bogus"),
            Err(StoreError::InvalidSpaceRole)
        );
        assert_eq!(
            SpaceDeviceState::from_str("bogus"),
            Err(StoreError::InvalidSpaceDeviceState)
        );
    }

    fn assert_accepted_epoch_projection_keeps_future_demotion_and_revocation_out_of_old_epoch_view()
    {
        let snapshot = StoredSpaceCapabilitySnapshot {
            authority: StoredSpaceAuthorityRecord {
                space_id: "space-a".into(),
                authority_state: SpaceAuthorityState::Active,
                current_epoch: 2,
                accepted_epoch: 1,
                sync_scope_id: "scope-a".into(),
                sync_stream_id: "stream-a".to_string(),
                last_authority_event_id: Some("authority-2".to_string()),
                created_at_unix_ms: 1,
                updated_at_unix_ms: 1,
            },
            members: vec![StoredSpaceMemberAuthorityRecord {
                space_id: "space-a".into(),
                participant_id: "participant-a".to_string(),
                account_subject: "account-a".to_string(),
                role: SpaceRole::Viewer,
                membership_state: SpaceMembershipState::Revoked,
                granted_at_epoch: 1,
                publish_denied_at_epoch: Some(2),
                revoked_at_epoch: Some(2),
                pre_admitted_until_unix_ms: None,
                accepted_at_unix_ms: None,
                created_at_unix_ms: 1,
                updated_at_unix_ms: 1,
                pre_admitted_invited_email: None,
            }],
            devices: vec![StoredSpaceDeviceAuthorityRecord {
                space_id: "space-a".into(),
                participant_id: "participant-a".to_string(),
                device_id: "device-a".to_string(),
                account_subject: "account-a".to_string(),
                device_binding_id: "device-a".to_string(),
                signing_public_key: vec![1, 2, 3],
                key_package_bytes: Vec::new(),
                device_state: SpaceDeviceState::Revoked,
                admitted_at_epoch: 1,
                revoked_at_epoch: Some(2),
                created_at_unix_ms: 1,
                updated_at_unix_ms: 1,
            }],
        };

        let projected = snapshot
            .project_sync_authority_state()
            .expect("old accepted epoch should project");
        let participant = &projected.participants[0];
        let device = &projected.devices[0];

        assert_eq!(participant.member_state, SyncMemberState::Active);
        assert_eq!(
            participant.publish_authority,
            SyncParticipantPublishAuthority::Allowed
        );
        assert_eq!(participant.publish_denied_at_epoch, None);
        assert_eq!(participant.removed_at_epoch, None);
        assert_eq!(device.device_state, SyncDeviceState::Active);
        assert_eq!(device.revoked_at_epoch, None);
    }

    #[test]
    fn space_authority_property_matrix() {
        assert_invalid_space_authority_component_parsing_is_specific();
        assert_accepted_epoch_projection_keeps_future_demotion_and_revocation_out_of_old_epoch_view(
        );
    }
}
