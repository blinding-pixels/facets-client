use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use facets_crypto::Zeroizing;
use facets_crypto::{verify_sync_link_callback_mac, SYNC_LINK_CALLBACK_SECRET_BYTES};
use rand_core::{OsRng, RngCore};

use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::RuntimeDiagnosticErrorClass;

const MAX_SYNC_LINK_CALLBACK_SUBJECT_BYTES: usize = 256;

#[derive(Default)]
pub struct SyncLinkCallbackProofSlot {
    attempt: std::sync::Mutex<Option<SyncLinkCallbackAttempt>>,
}

struct SyncLinkCallbackAttempt {
    link_challenge_id: String,
    website_url: String,
    expires_at_unix_ms: u64,
    proof: SyncLinkCallbackProof,
}

enum SyncLinkCallbackProof {
    AwaitingCallback(Zeroizing<[u8; SYNC_LINK_CALLBACK_SECRET_BYTES]>),
    Verified { clerk_subject_id: String },
}

impl SyncLinkCallbackProofSlot {
    pub(crate) fn begin(
        &self,
        link_challenge_id: &str,
        website_url: &str,
        expires_at_unix_ms: u64,
    ) -> Result<(), RuntimeDiagnosticErrorClass> {
        let mut secret = Zeroizing::new([0_u8; SYNC_LINK_CALLBACK_SECRET_BYTES]);
        OsRng.fill_bytes(secret.as_mut());
        let mut attempt = self
            .attempt
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNAVAILABLE
            })?;
        *attempt = Some(SyncLinkCallbackAttempt {
            link_challenge_id: link_challenge_id.to_string(),
            website_url: website_url.to_string(),
            expires_at_unix_ms,
            proof: SyncLinkCallbackProof::AwaitingCallback(secret),
        });
        Ok(())
    }

    pub(crate) fn browser_url(
        &self,
        link_challenge_id: &str,
        now_unix_ms: u64,
    ) -> Result<Zeroizing<String>, RuntimeDiagnosticErrorClass> {
        let mut attempt = self
            .attempt
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNAVAILABLE
            })?;
        let attempt = current_attempt(&mut attempt, link_challenge_id, now_unix_ms)?;
        let SyncLinkCallbackProof::AwaitingCallback(secret) = &attempt.proof else {
            return Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_REPLAYED);
        };
        Ok(Zeroizing::new(format!(
            "{}#s={}",
            attempt.website_url,
            URL_SAFE_NO_PAD.encode(secret.as_slice())
        )))
    }

    pub(crate) fn verify(
        &self,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        link_challenge_id: &str,
        clerk_subject_id: &str,
        mac_base64url: &str,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeDiagnosticErrorClass> {
        let mut attempt = self
            .attempt
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNAVAILABLE
            })?;
        let attempt = current_attempt(&mut attempt, link_challenge_id, now_unix_ms)?;
        let SyncLinkCallbackProof::AwaitingCallback(secret) = &attempt.proof else {
            return Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_REPLAYED);
        };
        if !sync_link_callback_subject_plausible(clerk_subject_id) {
            return Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_INVALID);
        }
        let mac = URL_SAFE_NO_PAD.decode(mac_base64url).map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_CALLBACK_MAC_BASE64,
                facets_runtime_foundation::Base64FailureSite::SecurityBase64Decode.class(&error),
                false,
            );
            RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_INVALID
        })?;
        if !verify_sync_link_callback_mac(secret, link_challenge_id, clerk_subject_id, &mac) {
            return Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_INVALID);
        }
        attempt.proof = SyncLinkCallbackProof::Verified {
            clerk_subject_id: clerk_subject_id.to_string(),
        };
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn verified_subject_for_test(
        &self,
        link_challenge_id: &str,
        now_unix_ms: u64,
    ) -> Result<String, RuntimeDiagnosticErrorClass> {
        self.verified_subject(link_challenge_id, now_unix_ms)
    }

    pub(crate) fn verified_subject(
        &self,
        link_challenge_id: &str,
        now_unix_ms: u64,
    ) -> Result<String, RuntimeDiagnosticErrorClass> {
        let mut attempt = self
            .attempt
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNAVAILABLE
            })?;
        match current_attempt(&mut attempt, link_challenge_id, now_unix_ms) {
            Ok(SyncLinkCallbackAttempt {
                proof: SyncLinkCallbackProof::Verified { clerk_subject_id },
                ..
            }) => Ok(clerk_subject_id.clone()),
            Ok(SyncLinkCallbackAttempt {
                proof: SyncLinkCallbackProof::AwaitingCallback(..),
                ..
            })
            | Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNKNOWN) => {
                Err(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_REQUIRED)
            }
            Err(reason) => Err(reason),
        }
    }
}

fn current_attempt<'a>(
    attempt: &'a mut Option<SyncLinkCallbackAttempt>,
    link_challenge_id: &str,
    now_unix_ms: u64,
) -> Result<&'a mut SyncLinkCallbackAttempt, RuntimeDiagnosticErrorClass> {
    let attempt = attempt
        .as_mut()
        .filter(|attempt| attempt.link_challenge_id == link_challenge_id)
        .ok_or(RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_UNKNOWN)?;
    if now_unix_ms >= attempt.expires_at_unix_ms {
        return Err(RuntimeDiagnosticErrorClass::SYNC_LINK_EXPIRED);
    }
    Ok(attempt)
}

fn sync_link_callback_subject_plausible(clerk_subject_id: &str) -> bool {
    !clerk_subject_id.is_empty()
        && clerk_subject_id.len() <= MAX_SYNC_LINK_CALLBACK_SUBJECT_BYTES
        && clerk_subject_id.trim() == clerk_subject_id
        && !clerk_subject_id.chars().any(char::is_control)
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn sync_link_browser_url(
        &self,
        link_challenge_id: &str,
    ) -> Result<Zeroizing<String>, RuntimeCommandReport> {
        let now_unix_ms = self.sync_link_callback_now_unix_ms()?;
        self.sync_link_callback_proof
            .browser_url(link_challenge_id, now_unix_ms)
            .map_err(|reason| RuntimeCommandReport::unavailable(self.authority.state(), reason))
    }

    pub fn verify_sync_link_callback(
        &self,
        link_challenge_id: &str,
        clerk_subject_id: &str,
        mac_base64url: &str,
    ) -> Result<(), RuntimeCommandReport> {
        let now_unix_ms = self.sync_link_callback_now_unix_ms()?;
        self.sync_link_callback_proof
            .verify(
                self.diagnostics,
                link_challenge_id,
                clerk_subject_id,
                mac_base64url,
                now_unix_ms,
            )
            .map_err(|reason| RuntimeCommandReport::unavailable(self.authority.state(), reason))
    }

    pub(crate) fn verified_sync_link_callback_subject(
        &self,
        link_challenge_id: &str,
    ) -> Result<String, RuntimeCommandReport> {
        let now_unix_ms = self.sync_link_callback_now_unix_ms()?;
        self.sync_link_callback_proof
            .verified_subject(link_challenge_id, now_unix_ms)
            .map_err(|reason| RuntimeCommandReport::unavailable(self.authority.state(), reason))
    }

    fn sync_link_callback_now_unix_ms(&self) -> Result<u64, RuntimeCommandReport> {
        facets_sync::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })
    }
}
