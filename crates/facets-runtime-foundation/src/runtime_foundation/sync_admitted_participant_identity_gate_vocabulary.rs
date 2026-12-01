#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmittedParticipantIdentityVerdict {
    Verified,
    AssertionUnavailable,
    AssertionMissing,
    AssertionInvalid,
    AccountKeyMismatch,
}
