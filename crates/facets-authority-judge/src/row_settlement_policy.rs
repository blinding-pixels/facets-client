use crate::{AuthorityHold, AuthorityRejection, AuthorityVerdict};
use facets_sync::{DataWait, RefusalReason, RetryReason, RowVerdict, Wait};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowOutcome {
    Authority(AuthorityVerdict),
    KeyingCatchupRequired,
    CounterAdvanceBoundExceeded,
    InvalidBody,
    ConflictingCarrier,
    LocalStoreFailure,
}

pub fn classify_row(outcome: RowOutcome) -> Option<RowVerdict> {
    match outcome {
        RowOutcome::Authority(verdict) => match verdict {
            AuthorityVerdict::Accepted { .. } => None,
            AuthorityVerdict::Rejected { reason } => Some(RowVerdict::Refuse(match reason {
                AuthorityRejection::PublishDenied => RefusalReason::PublishDenied,
                AuthorityRejection::RemovedAuthor => RefusalReason::RemovedAuthor,
            })),
            AuthorityVerdict::NeedsEpoch { .. } => {
                Some(RowVerdict::Wait(Wait::Data(DataWait::KeyForEpoch)))
            }
            AuthorityVerdict::Held { reason } => Some(match reason {
                AuthorityHold::UnknownAuthorityFrontier
                | AuthorityHold::ParticipantNotGranted
                | AuthorityHold::DeviceNotGranted
                | AuthorityHold::MissingFrontierState
                | AuthorityHold::InvalidAuthorityState => {
                    RowVerdict::Wait(Wait::Data(DataWait::KeyForEpoch))
                }
                AuthorityHold::InvalidPublicData
                | AuthorityHold::MissingAuthorParticipantId
                | AuthorityHold::MissingAuthorDeviceId
                | AuthorityHold::MissingAuthorityFrontierId
                | AuthorityHold::MissingAuthorDeviceSignature
                | AuthorityHold::MalformedAuthorityFrontierId
                | AuthorityHold::ScopeMismatch
                | AuthorityHold::StreamMismatch
                | AuthorityHold::FrontierEpochMismatch
                | AuthorityHold::AuthorityFrontierMismatch
                | AuthorityHold::DeviceRevoked
                | AuthorityHold::DeviceSignatureMismatch => {
                    RowVerdict::Refuse(RefusalReason::UnverifiedAuthority)
                }
            }),
        },
        RowOutcome::KeyingCatchupRequired => {
            Some(RowVerdict::Wait(Wait::Data(DataWait::KeyForEpoch)))
        }
        RowOutcome::CounterAdvanceBoundExceeded => {
            Some(RowVerdict::Wait(Wait::Data(DataWait::CounterAdvanceBound)))
        }
        RowOutcome::InvalidBody => Some(RowVerdict::Refuse(RefusalReason::InvalidBody)),
        RowOutcome::ConflictingCarrier => {
            Some(RowVerdict::Refuse(RefusalReason::ConflictingCarrier))
        }
        RowOutcome::LocalStoreFailure => Some(RowVerdict::Retry(RetryReason::LocalStoreFailure)),
    }
}

pub fn classify_unapplied_row(outcome: RowOutcome) -> RowVerdict {
    classify_row(outcome).expect("an unapplied row carries an authority or delivery failure")
}
