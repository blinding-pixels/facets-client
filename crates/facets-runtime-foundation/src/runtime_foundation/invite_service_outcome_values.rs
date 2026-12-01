#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccountInviteObligationsReport {
    pub durable_work_created: bool,
    pub first_unexpected_unavailable_reason: Option<&'static str>,
    pub retry: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpiredInviteSettlementOutcome {
    Settled,
    NothingExpired,
    AwaitingSpaceReadThrough,
    Pending(crate::RuntimeDiagnosticErrorClass),
    Failed(crate::RuntimeDiagnosticErrorClass),
}
