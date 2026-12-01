use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const MANUAL_VERIFICATION_SESSION_TTL_MS: u64 = 5 * 60 * 1_000;
const MAX_MANUAL_VERIFICATION_SESSIONS: usize = 64;
const SESSION_UNAVAILABLE: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_UNAVAILABLE;

pub struct ManualVerificationSessionRegistry {
    sessions: Mutex<BTreeMap<String, ManualVerificationSessionState>>,
    next_session_id: AtomicU64,
}

impl Default for ManualVerificationSessionRegistry {
    fn default() -> Self {
        Self {
            sessions: Mutex::new(BTreeMap::new()),
            next_session_id: AtomicU64::new(1),
        }
    }
}

struct ManualVerificationSession {
    session_id: String,
    local_account_id: String,
    peer_account_id: String,
    peer_pin_entry_id: String,
    peer_binding_public_key: Vec<u8>,
    local_binding_public_key: Vec<u8>,
    fingerprint_digest_sha256: [u8; 32],
    expires_at_unix_ms: u64,
    pending_user_presence_challenge_sha256_hex: Option<String>,
    pending_user_presence_active_pin_entry_id: Option<String>,
}

#[allow(
    clippy::large_enum_variant,
    reason = "boxing the available session would add a second allocation per reservation"
)]
enum ManualVerificationSessionState {
    Available(ManualVerificationSession),
    Reserved {
        reservation_id: u64,
        expires_at_unix_ms: u64,
    },
}

impl ManualVerificationSessionState {
    fn expires_at_unix_ms(&self) -> u64 {
        match self {
            Self::Available(session) => session.expires_at_unix_ms,
            Self::Reserved {
                expires_at_unix_ms, ..
            } => *expires_at_unix_ms,
        }
    }

    fn is_available(&self) -> bool {
        matches!(self, Self::Available(_))
    }
}

pub(crate) struct ManualVerificationReservation {
    reservation_id: u64,
    session: ManualVerificationSession,
}

pub(crate) enum ManualVerificationReserveError {
    Poisoned,
    Missing,
    Unavailable,
}

impl ManualVerificationReservation {
    pub(crate) fn session_id(&self) -> &str {
        &self.session.session_id
    }

    pub(crate) fn local_account_id(&self) -> &str {
        &self.session.local_account_id
    }

    pub(crate) fn peer_account_id(&self) -> &str {
        &self.session.peer_account_id
    }

    pub(crate) fn peer_pin_entry_id(&self) -> &str {
        &self.session.peer_pin_entry_id
    }

    pub(crate) fn peer_binding_public_key(&self) -> &[u8] {
        &self.session.peer_binding_public_key
    }

    pub(crate) fn local_binding_public_key(&self) -> &[u8] {
        &self.session.local_binding_public_key
    }

    pub(crate) fn fingerprint_digest_sha256(&self) -> &[u8; 32] {
        &self.session.fingerprint_digest_sha256
    }

    pub(crate) fn expires_at_unix_ms(&self) -> u64 {
        self.session.expires_at_unix_ms
    }

    pub(crate) fn pending_user_presence_challenge_sha256_hex(&self) -> Option<&str> {
        self.session
            .pending_user_presence_challenge_sha256_hex
            .as_deref()
    }

    pub(crate) fn pending_user_presence_active_pin_entry_id(&self) -> Option<&str> {
        self.session
            .pending_user_presence_active_pin_entry_id
            .as_deref()
    }

    pub(crate) fn set_pending_user_presence(
        &mut self,
        challenge_sha256_hex: String,
        active_pin_entry_id: String,
    ) {
        self.session.pending_user_presence_challenge_sha256_hex = Some(challenge_sha256_hex);
        self.session.pending_user_presence_active_pin_entry_id = Some(active_pin_entry_id);
    }
}

impl ManualVerificationSessionRegistry {
    #[cfg(feature = "test-support")]
    pub fn allocate_session_id(&self, local_account_id: &str, peer_account_id: &str) -> String {
        self.allocate_session_id_within_security_engine(local_account_id, peer_account_id)
    }

    pub(crate) fn allocate_session_id_within_security_engine(
        &self,
        local_account_id: &str,
        peer_account_id: &str,
    ) -> String {
        let sequence = self.next_session_id.fetch_add(1, Ordering::SeqCst);
        format!("manual-verification::{local_account_id}::{peer_account_id}::{sequence}")
    }

    #[cfg(feature = "test-support")]
    pub fn install_session(
        &self,
        session_id: String,
        local_account_id: String,
        peer_account_id: String,
        peer_pin_entry_id: String,
        peer_binding_public_key: Vec<u8>,
        local_binding_public_key: Vec<u8>,
        fingerprint_digest_sha256: [u8; 32],
        now_unix_ms: u64,
    ) -> Result<(String, u64), crate::RuntimeDiagnosticErrorClass> {
        self.install_session_within_security_engine(
            session_id,
            local_account_id,
            peer_account_id,
            peer_pin_entry_id,
            peer_binding_public_key,
            local_binding_public_key,
            fingerprint_digest_sha256,
            now_unix_ms,
        )
    }

    pub(crate) fn install_session_within_security_engine(
        &self,
        session_id: String,
        local_account_id: String,
        peer_account_id: String,
        peer_pin_entry_id: String,
        peer_binding_public_key: Vec<u8>,
        local_binding_public_key: Vec<u8>,
        fingerprint_digest_sha256: [u8; 32],
        now_unix_ms: u64,
    ) -> Result<(String, u64), crate::RuntimeDiagnosticErrorClass> {
        let expires_at_unix_ms = now_unix_ms.saturating_add(MANUAL_VERIFICATION_SESSION_TTL_MS);
        let session = ManualVerificationSession {
            session_id: session_id.clone(),
            local_account_id,
            peer_account_id,
            peer_pin_entry_id,
            peer_binding_public_key,
            local_binding_public_key,
            fingerprint_digest_sha256,
            expires_at_unix_ms,
            pending_user_presence_challenge_sha256_hex: None,
            pending_user_presence_active_pin_entry_id: None,
        };
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        if !prune_sessions(&mut sessions, now_unix_ms) {
            return Err(SESSION_UNAVAILABLE);
        }
        sessions.insert(
            session_id.clone(),
            ManualVerificationSessionState::Available(session),
        );
        Ok((session_id, expires_at_unix_ms))
    }

    pub(crate) fn dismiss_session(
        &self,
        session_id: &str,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        if matches!(
            sessions.get(session_id),
            Some(ManualVerificationSessionState::Available(_))
        ) {
            sessions.remove(session_id);
        }
        Ok(())
    }

    pub(crate) fn reserve_session(
        &self,
        session_id: &str,
    ) -> Result<ManualVerificationReservation, ManualVerificationReserveError> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ManualVerificationReserveError::Poisoned)?;
        let Some(current) = sessions.remove(session_id) else {
            return Err(ManualVerificationReserveError::Missing);
        };
        match current {
            ManualVerificationSessionState::Available(session) => {
                let reservation_id = self.next_session_id.fetch_add(1, Ordering::SeqCst);
                sessions.insert(
                    session_id.to_string(),
                    ManualVerificationSessionState::Reserved {
                        reservation_id,
                        expires_at_unix_ms: session.expires_at_unix_ms,
                    },
                );
                Ok(ManualVerificationReservation {
                    reservation_id,
                    session,
                })
            }
            reserved @ ManualVerificationSessionState::Reserved { .. } => {
                sessions.insert(session_id.to_string(), reserved);
                Err(ManualVerificationReserveError::Unavailable)
            }
        }
    }

    pub(crate) fn restore_session(
        &self,
        reservation: ManualVerificationReservation,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        if !reservation_matches(&sessions, &reservation) {
            return Err(SESSION_UNAVAILABLE);
        }
        sessions.insert(
            reservation.session.session_id.clone(),
            ManualVerificationSessionState::Available(reservation.session),
        );
        Ok(())
    }

    pub(crate) fn consume_session(
        &self,
        reservation: &ManualVerificationReservation,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        if !reservation_matches(&sessions, reservation) {
            return Err(SESSION_UNAVAILABLE);
        }
        sessions.remove(&reservation.session.session_id);
        Ok(())
    }

    pub(crate) fn restore_consumed_session(
        &self,
        reservation: ManualVerificationReservation,
        now_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.restore_consumed_session_inner(reservation, now_unix_ms)
    }

    fn restore_consumed_session_inner(
        &self,
        reservation: ManualVerificationReservation,
        now_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        if reservation.session.expires_at_unix_ms <= now_unix_ms
            || sessions.contains_key(&reservation.session.session_id)
            || !prune_sessions(&mut sessions, now_unix_ms)
        {
            return Err(SESSION_UNAVAILABLE);
        }
        sessions.insert(
            reservation.session.session_id.clone(),
            ManualVerificationSessionState::Available(reservation.session),
        );
        Ok(())
    }

    pub fn reset_sessions(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SESSION_UNAVAILABLE)?;
        sessions.clear();
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn mutex_available_for_test(&self) -> bool {
        self.sessions.try_lock().is_ok()
    }

    #[cfg(feature = "test-support")]
    pub fn len_for_test(&self) -> usize {
        self.sessions.lock().expect("sessions should lock").len()
    }

    #[cfg(feature = "test-support")]
    pub fn contains_for_test(&self, session_id: &str) -> bool {
        self.sessions
            .lock()
            .expect("sessions should lock")
            .contains_key(session_id)
    }

    #[cfg(feature = "test-support")]
    pub fn expire_available_for_test(&self, session_id: &str) {
        let mut sessions = self.sessions.lock().expect("sessions should lock");
        let Some(ManualVerificationSessionState::Available(session)) = sessions.get_mut(session_id)
        else {
            panic!("session should be available");
        };
        session.expires_at_unix_ms = 0;
    }

    #[cfg(feature = "test-support")]
    pub fn poison_for_test(&self) {
        let _guard = self.sessions.lock().expect("sessions should lock");
        panic!("poison manual verification registry");
    }

    #[cfg(feature = "test-support")]
    pub fn is_empty_for_test(&self) -> bool {
        self.sessions
            .lock()
            .expect("sessions should lock")
            .is_empty()
    }
}

fn reservation_matches(
    sessions: &BTreeMap<String, ManualVerificationSessionState>,
    reservation: &ManualVerificationReservation,
) -> bool {
    matches!(
        sessions.get(&reservation.session.session_id),
        Some(ManualVerificationSessionState::Reserved { reservation_id, .. })
            if *reservation_id == reservation.reservation_id
    )
}

fn prune_sessions(
    sessions: &mut BTreeMap<String, ManualVerificationSessionState>,
    now_unix_ms: u64,
) -> bool {
    sessions.retain(|_, state| !state.is_available() || state.expires_at_unix_ms() > now_unix_ms);
    while sessions.len() >= MAX_MANUAL_VERIFICATION_SESSIONS {
        let Some(oldest_session_id) = sessions
            .iter()
            .filter(|(_, state)| state.is_available())
            .min_by_key(|(_, state)| state.expires_at_unix_ms())
            .map(|(session_id, _)| session_id.clone())
        else {
            return false;
        };
        sessions.remove(&oldest_session_id);
    }
    true
}

#[cfg(feature = "test-support")]
pub struct RuntimeProgramManualReservationFixture(ManualVerificationReservation);

#[cfg(feature = "test-support")]
impl ManualVerificationSessionRegistry {
    pub fn test_support_reserve_session(
        &self,
        session_id: &str,
    ) -> Result<RuntimeProgramManualReservationFixture, impl Sized> {
        self.reserve_session(session_id)
            .map(RuntimeProgramManualReservationFixture)
    }

    pub fn test_support_consume_session(
        &self,
        reservation: &RuntimeProgramManualReservationFixture,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.consume_session(&reservation.0)
    }

    pub fn test_support_restore_consumed_session(
        &self,
        reservation: RuntimeProgramManualReservationFixture,
        now: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.restore_consumed_session_inner(reservation.0, now)
    }
}
