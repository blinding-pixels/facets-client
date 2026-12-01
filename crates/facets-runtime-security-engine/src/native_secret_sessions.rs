#[path = "native_secret_sessions/manual_verification_session_registry.rs"]
mod manual_verification;
pub use manual_verification::ManualVerificationSessionRegistry;
pub(crate) use manual_verification::{
    ManualVerificationReservation, ManualVerificationReserveError,
};
