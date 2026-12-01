use crate::runtime_capabilities::RuntimeSpaceAccess;
use crate::runtime_foundation::command_status::RuntimeCommandReport;

pub trait SecurityEngineRuntimeHost:
    RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeAccountBootstrapRead
{
    fn confirm_manual_verification_user_presence(
        &self,
        challenge: crate::ManualVerificationUserPresenceChallenge,
    ) -> Result<crate::ManualVerificationUserPresenceReceipt, crate::AccountProviderError>;
    fn verify_platform_unlock_proof(
        &self,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
        purpose: crate::RuntimePlatformUnlockPurpose,
    ) -> Result<(), RuntimeCommandReport>;
    fn account_unavailable(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> RuntimeCommandReport;
}
