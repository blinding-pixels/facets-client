use super::AccountVerificationProvider;

#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailableAccountVerificationProvider;

impl AccountVerificationProvider for UnavailableAccountVerificationProvider {}
