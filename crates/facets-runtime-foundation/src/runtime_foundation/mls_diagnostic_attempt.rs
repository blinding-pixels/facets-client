#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenMlsApplicationDiagnosticAttempt {
    pub group_token: (u64, u64),
    pub stream_token: (u64, u64),
    pub application_semantic: &'static str,
    pub stream_role: &'static str,
    pub public_epoch_relation: &'static str,
}

impl OpenMlsApplicationDiagnosticAttempt {
    pub fn with_application_semantic(mut self, application_semantic: &'static str) -> Self {
        self.application_semantic = application_semantic;
        self
    }
}
