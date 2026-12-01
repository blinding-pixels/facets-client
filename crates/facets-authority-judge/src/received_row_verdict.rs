use facets_sync::{RelaySignedHeader, SyncAuthorityError, SyncAuthorityState, SyncEnvelope};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityVerdict {
    Accepted {
        author: RelaySignedHeader,
        origin: AuthorityOrigin,
    },
    Rejected {
        reason: AuthorityRejection,
    },
    Held {
        reason: AuthorityHold,
    },
    NeedsEpoch {
        epoch: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityOrigin {
    Authored,
    Carried { carrier_device_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorityRejection {
    PublishDenied,
    RemovedAuthor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorityHold {
    InvalidPublicData,
    InvalidAuthorityState,
    MissingAuthorParticipantId,
    MissingAuthorDeviceId,
    MissingAuthorityFrontierId,
    MissingAuthorDeviceSignature,
    MalformedAuthorityFrontierId,
    MissingFrontierState,
    ScopeMismatch,
    StreamMismatch,
    FrontierEpochMismatch,
    AuthorityFrontierMismatch,
    ParticipantNotGranted,
    DeviceNotGranted,
    DeviceRevoked,
    DeviceSignatureMismatch,
    UnknownAuthorityFrontier,
}

impl AuthorityVerdict {
    pub fn from_error(error: SyncAuthorityError, epoch: Option<u64>) -> Self {
        match error {
            SyncAuthorityError::ParticipantPublishDenied => Self::Rejected {
                reason: AuthorityRejection::PublishDenied,
            },
            SyncAuthorityError::ParticipantRemoved => Self::Rejected {
                reason: AuthorityRejection::RemovedAuthor,
            },
            SyncAuthorityError::UnknownAuthorityFrontier => match epoch {
                Some(epoch) => Self::NeedsEpoch { epoch },
                None => Self::Held {
                    reason: AuthorityHold::UnknownAuthorityFrontier,
                },
            },
            SyncAuthorityError::InvalidPublicData
            | SyncAuthorityError::PublicDataJsonIo
            | SyncAuthorityError::PublicDataJsonSyntax
            | SyncAuthorityError::PublicDataJsonData
            | SyncAuthorityError::PublicDataJsonEof => Self::Held {
                reason: AuthorityHold::InvalidPublicData,
            },
            SyncAuthorityError::InvalidAuthorityState => Self::Held {
                reason: AuthorityHold::InvalidAuthorityState,
            },
            SyncAuthorityError::MissingAuthorParticipantId => Self::Held {
                reason: AuthorityHold::MissingAuthorParticipantId,
            },
            SyncAuthorityError::MissingAuthorDeviceId => Self::Held {
                reason: AuthorityHold::MissingAuthorDeviceId,
            },
            SyncAuthorityError::MissingAuthorityFrontierId => Self::Held {
                reason: AuthorityHold::MissingAuthorityFrontierId,
            },
            SyncAuthorityError::MissingAuthorDeviceSignature => Self::Held {
                reason: AuthorityHold::MissingAuthorDeviceSignature,
            },
            SyncAuthorityError::MalformedAuthorityFrontierId => Self::Held {
                reason: AuthorityHold::MalformedAuthorityFrontierId,
            },
            SyncAuthorityError::MissingFrontierState => Self::Held {
                reason: AuthorityHold::MissingFrontierState,
            },
            SyncAuthorityError::ScopeMismatch => Self::Held {
                reason: AuthorityHold::ScopeMismatch,
            },
            SyncAuthorityError::StreamMismatch => Self::Held {
                reason: AuthorityHold::StreamMismatch,
            },
            SyncAuthorityError::FrontierEpochMismatch => Self::Held {
                reason: AuthorityHold::FrontierEpochMismatch,
            },
            SyncAuthorityError::AuthorityFrontierMismatch => Self::Held {
                reason: AuthorityHold::AuthorityFrontierMismatch,
            },
            SyncAuthorityError::ParticipantNotGranted => Self::Held {
                reason: AuthorityHold::ParticipantNotGranted,
            },
            SyncAuthorityError::DeviceNotGranted => Self::Held {
                reason: AuthorityHold::DeviceNotGranted,
            },
            SyncAuthorityError::DeviceRevoked => Self::Held {
                reason: AuthorityHold::DeviceRevoked,
            },
            SyncAuthorityError::DeviceSignatureMismatch => Self::Held {
                reason: AuthorityHold::DeviceSignatureMismatch,
            },
        }
    }

    pub fn from_replay_error(
        error: SyncAuthorityError,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
    ) -> Self {
        if envelope.epoch > authority.accepted_epoch {
            return Self::NeedsEpoch {
                epoch: envelope.epoch,
            };
        }
        Self::from_error(error, Some(envelope.epoch))
    }

    pub fn evaluate_replay(
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        author: &crate::EnvelopeAuthorSignature,
    ) -> Result<Self, SyncAuthorityError> {
        crate::evaluate_replay_envelope(authority, envelope, author).map(|author| Self::Accepted {
            author,
            origin: AuthorityOrigin::Authored,
        })
    }

    pub fn closes_publish_intent(&self) -> bool {
        matches!(
            self,
            Self::Rejected {
                reason: AuthorityRejection::PublishDenied | AuthorityRejection::RemovedAuthor
            } | Self::Held {
                reason: AuthorityHold::DeviceRevoked
            }
        )
    }
}
