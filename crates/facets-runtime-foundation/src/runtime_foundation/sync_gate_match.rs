#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncGateMatch {
    Missing,
    Mismatch,
    Matched,
}
