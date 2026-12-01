#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncProgressExecutorHandoff {
    ReclassifyDurableState,
    ScopeDenied,
    ScopeRetry,
    GlobalRetry,
}
