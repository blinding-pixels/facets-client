use facets_store::{NewSpaceMemberAuthorityRecord, SpaceMembershipState, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MembershipState {
    Invited { effective_epoch: u64 },
    Admitted { effective_epoch: u64 },
    Active { effective_epoch: u64 },
    PublishDenied { effective_epoch: u64 },
    Revoked { effective_epoch: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MembershipTransition {
    Admit {
        effective_epoch: u64,
    },
    Activate {
        effective_epoch: u64,
    },
    ChangeRole {
        effective_epoch: u64,
        may_publish: bool,
    },
    DenyPublish {
        effective_epoch: u64,
    },
    Revoke {
        effective_epoch: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistedMembershipTransition {
    ChangeRole,
    Revoke,
}

impl MembershipState {
    pub(super) fn apply(self, transition: MembershipTransition) -> Result<Self, StoreError> {
        use MembershipState::{Active, Admitted, Invited, PublishDenied, Revoked};
        use MembershipTransition::{Activate, Admit, ChangeRole, DenyPublish, Revoke};

        let current_epoch = self.effective_epoch();
        let next = match (self, transition) {
            (Invited { .. }, Admit { effective_epoch }) if effective_epoch > current_epoch => {
                Admitted { effective_epoch }
            }
            (Admitted { .. }, Activate { effective_epoch }) if effective_epoch >= current_epoch => {
                Active { effective_epoch }
            }
            (
                Active { .. },
                ChangeRole {
                    effective_epoch,
                    may_publish: true,
                },
            ) if effective_epoch >= current_epoch => Active { effective_epoch },
            (
                Active { .. },
                ChangeRole {
                    effective_epoch,
                    may_publish: false,
                }
                | DenyPublish { effective_epoch },
            ) if effective_epoch >= current_epoch => PublishDenied { effective_epoch },
            (
                PublishDenied { .. },
                ChangeRole {
                    effective_epoch,
                    may_publish: true,
                },
            ) if effective_epoch >= current_epoch => Active { effective_epoch },
            (
                PublishDenied { .. },
                ChangeRole {
                    effective_epoch,
                    may_publish: false,
                }
                | DenyPublish { effective_epoch },
            ) if effective_epoch >= current_epoch => PublishDenied { effective_epoch },
            (Active { .. } | PublishDenied { .. }, Revoke { effective_epoch })
                if effective_epoch > current_epoch =>
            {
                Revoked { effective_epoch }
            }
            _ => {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                })
            }
        };
        Ok(next)
    }

    const fn effective_epoch(self) -> u64 {
        match self {
            Self::Invited { effective_epoch }
            | Self::Admitted { effective_epoch }
            | Self::Active { effective_epoch }
            | Self::PublishDenied { effective_epoch }
            | Self::Revoked { effective_epoch } => effective_epoch,
        }
    }
}

pub(super) fn validate_persisted_transition(
    current: &NewSpaceMemberAuthorityRecord,
    next: &NewSpaceMemberAuthorityRecord,
    transition: PersistedMembershipTransition,
    effective_epoch: u64,
) -> Result<(), StoreError> {
    if current.space_id != next.space_id
        || current.participant_id != next.participant_id
        || current.account_subject != next.account_subject
        || current.granted_at_epoch != next.granted_at_epoch
        || current.membership_state != SpaceMembershipState::Active
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: facets_store::StoreSpaceAuthorityCause::Direct,
        });
    }

    let current_state = state_from_record(current)?;
    let expected = match transition {
        PersistedMembershipTransition::ChangeRole => {
            if next.membership_state != SpaceMembershipState::Active
                || next.revoked_at_epoch.is_some()
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                });
            }
            match next.publish_denied_at_epoch {
                Some(_) => {
                    current_state.apply(MembershipTransition::DenyPublish { effective_epoch })?
                }
                None => current_state.apply(MembershipTransition::ChangeRole {
                    effective_epoch,
                    may_publish: true,
                })?,
            }
        }
        PersistedMembershipTransition::Revoke => {
            if next.membership_state != SpaceMembershipState::Revoked
                || next.publish_denied_at_epoch != current.publish_denied_at_epoch
                || next.revoked_at_epoch != Some(effective_epoch)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                });
            }
            current_state.apply(MembershipTransition::Revoke { effective_epoch })?
        }
    };

    match expected {
        MembershipState::Active { .. }
            if next.membership_state == SpaceMembershipState::Active
                && next.publish_denied_at_epoch.is_none()
                && next.revoked_at_epoch.is_none() =>
        {
            Ok(())
        }
        MembershipState::PublishDenied { effective_epoch }
            if next.membership_state == SpaceMembershipState::Active
                && next.publish_denied_at_epoch == Some(effective_epoch)
                && next.revoked_at_epoch.is_none() =>
        {
            Ok(())
        }
        MembershipState::Revoked { effective_epoch }
            if next.membership_state == SpaceMembershipState::Revoked
                && next.revoked_at_epoch == Some(effective_epoch) =>
        {
            Ok(())
        }
        _ => Err(StoreError::InvalidSpaceAuthorityState {
            cause: facets_store::StoreSpaceAuthorityCause::Direct,
        }),
    }
}

fn state_from_record(
    record: &NewSpaceMemberAuthorityRecord,
) -> Result<MembershipState, StoreError> {
    match record.membership_state {
        SpaceMembershipState::Active => Ok(match record.publish_denied_at_epoch {
            Some(effective_epoch) => MembershipState::PublishDenied { effective_epoch },
            None => MembershipState::Active {
                effective_epoch: record.granted_at_epoch,
            },
        }),
        SpaceMembershipState::Revoked => record
            .revoked_at_epoch
            .map(|effective_epoch| MembershipState::Revoked { effective_epoch })
            .ok_or(StoreError::InvalidSpaceAuthorityState {
                cause: facets_store::StoreSpaceAuthorityCause::Direct,
            }),
    }
}
