use facets_sync::RelayClientError;
use std::{future::Future, pin::Pin};
pub type MlsArtifactReadFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, RelayClientError>> + Send + 'a>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MlsArtifactReceiveReport {
    pub fetched: usize,
    pub welcomes_observed: usize,
    pub welcomes_processed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinerWelcomeMlsArtifactsOutcome {
    Processed(MlsArtifactReceiveReport),
    WelcomeNotAddressed(MlsArtifactReceiveReport),
}
