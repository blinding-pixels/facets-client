#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionSendStart {
    Send,
    CancelledForRemovedDevice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionLeaseSendCheck {
    Open,
    MarginSpent,
    Lapsed,
}
