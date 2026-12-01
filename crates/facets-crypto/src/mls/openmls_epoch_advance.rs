use super::openmls_group_state::validate_openmls_persisted_epoch;
use crate::{EnvelopeCryptoError, OpenMlsPersistedEpoch};
use subtle::ConstantTimeEq;

#[derive(PartialEq, Eq)]
pub struct OpenMlsVerifiedEpochAdvance {
    current_epoch: OpenMlsPersistedEpoch,
    next_epoch: OpenMlsPersistedEpoch,
}

impl std::fmt::Debug for OpenMlsVerifiedEpochAdvance {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsVerifiedEpochAdvance")
            .field("current_epoch", &self.current_epoch)
            .field("next_epoch", &self.next_epoch)
            .finish()
    }
}

impl OpenMlsVerifiedEpochAdvance {
    pub fn current_epoch(&self) -> &OpenMlsPersistedEpoch {
        &self.current_epoch
    }

    pub fn next_epoch(&self) -> &OpenMlsPersistedEpoch {
        &self.next_epoch
    }

    pub fn into_epochs(self) -> (OpenMlsPersistedEpoch, OpenMlsPersistedEpoch) {
        (self.current_epoch, self.next_epoch)
    }
}

pub fn verify_openmls_epoch_advance(
    current_epoch: OpenMlsPersistedEpoch,
    next_epoch: OpenMlsPersistedEpoch,
) -> Result<OpenMlsVerifiedEpochAdvance, EnvelopeCryptoError> {
    if current_epoch.scope_id != next_epoch.scope_id {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    if next_epoch.epoch <= current_epoch.epoch
        || next_epoch.epoch != current_epoch.epoch.saturating_add(1)
    {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    if *current_epoch.serialized_group_state == *next_epoch.serialized_group_state {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    let current_exporter = current_epoch.exporter_secret.expose_bytes();
    let next_exporter = next_epoch.exporter_secret.expose_bytes();
    if current_exporter.is_empty() || next_exporter.is_empty() {
        return Err(EnvelopeCryptoError::EmptyKeyMaterial);
    }
    if current_exporter.len() == next_exporter.len()
        && bool::from(current_exporter.ct_eq(next_exporter))
    {
        return Err(EnvelopeCryptoError::InvalidEpoch);
    }
    validate_openmls_persisted_epoch(&current_epoch)?;
    validate_openmls_persisted_epoch(&next_epoch)?;

    Ok(OpenMlsVerifiedEpochAdvance {
        current_epoch,
        next_epoch,
    })
}

pub(crate) fn verified_openmls_epoch_advance(
    current_epoch: OpenMlsPersistedEpoch,
    next_epoch: OpenMlsPersistedEpoch,
) -> Result<OpenMlsVerifiedEpochAdvance, EnvelopeCryptoError> {
    verify_openmls_epoch_advance(current_epoch, next_epoch)
}
