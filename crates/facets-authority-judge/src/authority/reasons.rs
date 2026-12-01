#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthorityCheckMode {
    Publish,
    SentRetry,
    Replay,
}
