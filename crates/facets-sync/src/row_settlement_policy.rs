#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowVerdict {
    Retry(RetryReason),
    Wait(Wait),
    Refuse(RefusalReason),
    ReasonGone(GoneReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryReason {
    LocalStoreFailure,
    LocalPreparation,
    RelayUnreachable,
    RelayRefusedForNow,
    OwnRequestInvalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Data(DataWait),
    Process(ProcessWait),
    Gate(Gate),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    Retry,
    LaneRead,
    AccountInbox,
    LocalChange,
    RelayData,
}

impl Wait {
    pub fn wake(self) -> Wake {
        match self {
            Self::Data(wait) => match wait {
                DataWait::KeyForEpoch | DataWait::SenderGap | DataWait::CounterAdvanceBound => {
                    Wake::RelayData
                }
                DataWait::PersonMustAct => Wake::LocalChange,
                DataWait::InviteeAnswer
                | DataWait::PersonClosesOpenSpaces
                | DataWait::InviteAheadOfLocalSpace => Wake::Retry,
            },
            Self::Process(wait) => match wait {
                ProcessWait::OwnAuthorityCatchUp
                | ProcessWait::OwnMembershipCatchUp
                | ProcessWait::ReadUpToPosition => Wake::LaneRead,
                ProcessWait::OwnMembershipChangeUnfinished | ProcessWait::GroupStateAdvanced => {
                    Wake::LocalChange
                }
                ProcessWait::LaneWindow => Wake::RelayData,
                ProcessWait::UploadsOutstanding => Wake::Retry,
            },
            Self::Gate(Gate::AccountNotLinked) => Wake::LocalChange,
        }
    }

    pub fn kind_label(self) -> &'static str {
        match self {
            Self::Data(_) => "data",
            Self::Process(_) => "process",
            Self::Gate(_) => "gate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataWait {
    KeyForEpoch,
    SenderGap,
    CounterAdvanceBound,
    PersonMustAct,
    InviteeAnswer,
    PersonClosesOpenSpaces,
    InviteAheadOfLocalSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessWait {
    OwnAuthorityCatchUp,
    OwnMembershipCatchUp,
    OwnMembershipChangeUnfinished,
    ReadUpToPosition,
    LaneWindow,
    GroupStateAdvanced,
    UploadsOutstanding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    AccountNotLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalReason {
    PublishDenied,
    RemovedAuthor,
    InvalidBody,
    ConflictingCarrier,
    UnverifiedAuthority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoneReason {
    Superseded,
    ActorLostAuthority,
    CannotBeAuthored,
    InviteNoLongerOwed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptReport {
    Delivered,
    NotPrepared(RetryReason),
    Waiting(Wait),
    RelayUnreachable,
    RelayRefused,
    RelayRefusedScope,
    NotAllowed(RefusalReason),
    RequestInvalid,
    SentWithoutAnswer,
    ReasonGone(GoneReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSettlement {
    pub verdict: RowVerdict,
    pub next_attempt_unix_ms: Option<u64>,
}

pub fn settle_attempt(
    report: AttemptReport,
    attempt_count: u64,
    now_unix_ms: u64,
) -> Option<RowSettlement> {
    let without_clock = |verdict| {
        Some(RowSettlement {
            verdict,
            next_attempt_unix_ms: None,
        })
    };
    let verdict = match report {
        AttemptReport::Delivered => return None,
        AttemptReport::SentWithoutAnswer => {
            return without_clock(RowVerdict::Wait(Wait::Process(
                ProcessWait::ReadUpToPosition,
            )))
        }
        AttemptReport::Waiting(wait) if wait.wake() == Wake::Retry => RowVerdict::Wait(wait),
        AttemptReport::Waiting(wait) => return without_clock(RowVerdict::Wait(wait)),
        AttemptReport::ReasonGone(reason) => return without_clock(RowVerdict::ReasonGone(reason)),
        AttemptReport::NotPrepared(reason) => RowVerdict::Retry(reason),
        AttemptReport::RelayRefusedScope => {
            RowVerdict::Wait(Wait::Process(ProcessWait::OwnMembershipCatchUp))
        }
        AttemptReport::RelayUnreachable => RowVerdict::Retry(RetryReason::RelayUnreachable),
        AttemptReport::RelayRefused => RowVerdict::Retry(RetryReason::RelayRefusedForNow),
        AttemptReport::NotAllowed(reason) => RowVerdict::Refuse(reason),
        AttemptReport::RequestInvalid => RowVerdict::Retry(RetryReason::OwnRequestInvalid),
    };
    Some(RowSettlement {
        verdict,
        next_attempt_unix_ms: Some(
            delivery_next_retry_unix_ms(now_unix_ms, attempt_count.saturating_add(1))
                .unwrap_or(u64::MAX),
        ),
    })
}

pub fn settle_attempt_after_relay_delay(
    report: AttemptReport,
    attempt_count: u64,
    now_unix_ms: u64,
    relay_retry_after_ms: Option<u64>,
) -> Option<RowSettlement> {
    let settlement = settle_attempt(report, attempt_count, now_unix_ms)?;
    let relay_floor_unix_ms = relay_retry_after_ms.map(|delay| now_unix_ms.saturating_add(delay));
    Some(RowSettlement {
        next_attempt_unix_ms: match (settlement.next_attempt_unix_ms, relay_floor_unix_ms) {
            (Some(next), Some(floor)) => Some(next.max(floor)),
            (next, _) => next,
        },
        ..settlement
    })
}

pub fn delivery_next_retry_unix_ms(now_unix_ms: u64, attempt_count: u64) -> Option<u64> {
    let exponent = attempt_count.saturating_sub(1).min(31);
    let multiplier = 1_u64 << exponent;
    let delay = 1_000_u64.saturating_mul(multiplier).min(60_000);
    now_unix_ms.checked_add(delay)
}

pub fn relay_error_class_failure(class: crate::RelayErrorClass) -> crate::RelayFailureClass {
    let retryable = matches!(
        class,
        crate::RelayErrorClass::RateLimited
            | crate::RelayErrorClass::Conflict
            | crate::RelayErrorClass::EpochReservationHeadMoved
            | crate::RelayErrorClass::AdmissionFrozen
            | crate::RelayErrorClass::SyncEpochSuperseded
            | crate::RelayErrorClass::RelayBehind
            | crate::RelayErrorClass::StaleQuotaReservation
            | crate::RelayErrorClass::Unavailable
    ) || class.awaits_account();
    if retryable {
        crate::RelayFailureClass::Retryable(class.as_str().to_string())
    } else {
        crate::RelayFailureClass::Refused(class.as_str().to_string())
    }
}

pub fn attempt_report_for_relay_failure(failure: &crate::RelayFailureClass) -> AttemptReport {
    match failure {
        crate::RelayFailureClass::Retryable(error_class)
        | crate::RelayFailureClass::Refused(error_class)
        | crate::RelayFailureClass::RequestInvalid(error_class)
            if error_class == crate::RelayErrorClass::ScopeDenied.as_str()
                || error_class == crate::RelayErrorClass::ScopeClosed.as_str() =>
        {
            AttemptReport::RelayRefusedScope
        }
        crate::RelayFailureClass::Retryable(_) => AttemptReport::RelayUnreachable,
        crate::RelayFailureClass::Refused(_) => AttemptReport::RelayRefused,
        crate::RelayFailureClass::RequestInvalid(_) => AttemptReport::RequestInvalid,
    }
}
