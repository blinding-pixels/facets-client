use serde::{Deserialize, Serialize};

use crate::StoreError;

use crate::{SpaceRole, SyncParticipantAuthority};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncParticipantRoleAssignment {
    pub role: SpaceRole,
    pub effective_at_epoch: u64,
}

impl SyncParticipantAuthority {
    pub fn role_at_epoch(&self, epoch: u64) -> Option<SpaceRole> {
        self.role_history
            .iter()
            .rev()
            .find(|assignment| assignment.effective_at_epoch <= epoch)
            .map(|assignment| assignment.role)
    }

    pub fn assign_role_at_epoch(
        &mut self,
        role: SpaceRole,
        effective_at_epoch: u64,
    ) -> Result<(), StoreError> {
        if effective_at_epoch <= self.granted_at_epoch
            || self
                .role_history
                .last()
                .is_none_or(|assignment| assignment.effective_at_epoch >= effective_at_epoch)
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        self.role_history.push(SyncParticipantRoleAssignment {
            role,
            effective_at_epoch,
        });
        self.role = role;
        Ok(())
    }
}

pub(crate) fn validate_participant_role_history(
    participant: &SyncParticipantAuthority,
    accepted_epoch: u64,
) -> Result<(), StoreError> {
    let Some(first) = participant.role_history.first() else {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    };
    if first.effective_at_epoch != participant.granted_at_epoch
        || participant
            .role_history
            .windows(2)
            .any(|pair| pair[0].effective_at_epoch >= pair[1].effective_at_epoch)
        || participant.role_history.last().is_none_or(|assignment| {
            assignment.role != participant.role || assignment.effective_at_epoch > accepted_epoch
        })
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}
