use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex, MutexGuard,
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand_core::{OsRng, RngCore};

const PROOF_UNAVAILABLE: crate::RuntimeDiagnosticErrorClass =
    crate::RuntimeDiagnosticErrorClass::RECOVERY_PROOF_UNAVAILABLE;

pub struct RecoveryPhraseSessionRegistry {
    display: Mutex<RecoveryPhraseDisplayState>,
    next_display_id: AtomicU64,
    reveal_proof_runtime_nonce: [u8; 16],
    reveal_proof_epoch: AtomicU64,
    proof: Mutex<RecoveryPhraseProofState>,
}

impl Default for RecoveryPhraseSessionRegistry {
    fn default() -> Self {
        Self {
            display: Mutex::new(RecoveryPhraseDisplayState::default()),
            next_display_id: AtomicU64::new(1),
            reveal_proof_runtime_nonce: random_reveal_proof_runtime_nonce(),
            reveal_proof_epoch: AtomicU64::new(0),
            proof: Mutex::new(RecoveryPhraseProofState::default()),
        }
    }
}

#[derive(Default, PartialEq, Eq)]
enum RecoveryPhraseDisplayState {
    #[default]
    Empty,
    Available(RecoveryPhraseDisplaySlot),
    Reserved {
        display_session_id: u64,
        reservation_id: u64,
    },
}

#[derive(PartialEq, Eq)]
struct RecoveryPhraseDisplaySlot {
    session: crate::RuntimeRecoveryPhraseDisplaySession,
    words: facets_crypto::RecoveryPhraseWords,
}

#[derive(PartialEq, Eq)]
pub(crate) struct RecoveryPhraseDisplayReservation {
    reservation_id: u64,
    slot: RecoveryPhraseDisplaySlot,
}

impl RecoveryPhraseDisplayReservation {
    pub(crate) fn challenge_slots(&self) -> &[crate::RuntimeRecoveryPhraseChallengeSlot] {
        &self.slot.session.challenge_slots
    }

    pub(crate) fn words(&self) -> &facets_crypto::RecoveryPhraseWords {
        &self.slot.words
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct RecoveryPhraseProofState {
    pending: Option<RecoveryPhraseProofSession>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecoveryPhraseProofSession {
    vault_lineage_id: String,
    display_session_id: u64,
    proof_nonce: String,
    confirmed_at_unix_ms: u64,
}

impl RecoveryPhraseSessionRegistry {
    pub fn reveal_proof_epoch(&self) -> ([u8; 16], u64) {
        (
            self.reveal_proof_runtime_nonce,
            self.reveal_proof_epoch.load(Ordering::SeqCst),
        )
    }

    pub fn consume_fresh_proof(
        &self,
        proof: &crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<(), FreshProofRequired> {
        let current = self.reveal_proof_epoch();
        if !proof.is_current_for_epoch(current) {
            return Err(FreshProofRequired);
        }
        let next = current.1.checked_add(1).ok_or(FreshProofRequired)?;
        match self.reveal_proof_epoch.compare_exchange(
            current.1,
            next,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => Ok(()),
            Err(u64::MIN..=u64::MAX) => Err(FreshProofRequired),
        }
    }

    fn lock_display_for_cleanup(
        &self,
    ) -> Result<MutexGuard<'_, RecoveryPhraseDisplayState>, crate::RuntimeDiagnosticErrorClass>
    {
        match self.display.lock() {
            Ok(state) => Ok(state),
            Err(poisoned) => {
                *poisoned.into_inner() = RecoveryPhraseDisplayState::Empty;
                Err(
                    crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable
                        .diagnostic_class(),
                )
            }
        }
    }

    fn lock_proof_for_cleanup(
        &self,
        poison_reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<MutexGuard<'_, RecoveryPhraseProofState>, crate::RuntimeDiagnosticErrorClass> {
        match self.proof.lock() {
            Ok(proof) => Ok(proof),
            Err(poisoned) => {
                *poisoned.into_inner() = RecoveryPhraseProofState::default();
                Err(poison_reason)
            }
        }
    }

    #[cfg(feature = "test-support")]
    pub fn allocate_display_id_for_test(&self) -> u64 {
        self.allocate_display_id()
    }

    pub(crate) fn allocate_display_id(&self) -> u64 {
        self.next_display_id.fetch_add(1, Ordering::SeqCst)
    }

    #[cfg(feature = "test-support")]
    pub fn install_display_for_test(
        &self,
        display_session_id: u64,
        words: facets_crypto::RecoveryPhraseWords,
        challenge_slots: Vec<crate::RuntimeRecoveryPhraseChallengeSlot>,
        revealed_at_unix_ms: u64,
        fresh_proof: &crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.install_display(
            display_session_id,
            words,
            challenge_slots,
            revealed_at_unix_ms,
            fresh_proof,
        )
    }

    pub(crate) fn install_display(
        &self,
        display_session_id: u64,
        words: facets_crypto::RecoveryPhraseWords,
        challenge_slots: Vec<crate::RuntimeRecoveryPhraseChallengeSlot>,
        revealed_at_unix_ms: u64,
        fresh_proof: &crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut state = self
            .display
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class()
            })?;
        if !fresh_proof.is_current_for_epoch(self.reveal_proof_epoch()) {
            return Err(crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED);
        }
        if matches!(&*state, RecoveryPhraseDisplayState::Reserved { .. }) {
            return Err(
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class(),
            );
        }
        *state = RecoveryPhraseDisplayState::Available(RecoveryPhraseDisplaySlot {
            session: crate::RuntimeRecoveryPhraseDisplaySession {
                display_session_id,
                challenge_slots,
                revealed_at_unix_ms,
                fresh_proof_source: fresh_proof.source(),
            },
            words,
        });
        Ok(())
    }

    pub(crate) fn dismiss_display(
        &self,
        display_session_id: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut state = self.lock_display_for_cleanup()?;
        if matches!(
            &*state,
            RecoveryPhraseDisplayState::Available(active)
                if active.session.display_session_id == display_session_id
        ) {
            *state = RecoveryPhraseDisplayState::Empty;
        }
        Ok(())
    }

    pub(crate) fn display_is_active(&self, display_session_id: u64) -> bool {
        let Ok(state) = self.display.lock() else {
            return false;
        };
        matches!(
            &*state,
            RecoveryPhraseDisplayState::Available(active)
                if active.session.display_session_id == display_session_id
        ) || matches!(
            &*state,
            RecoveryPhraseDisplayState::Reserved {
                display_session_id: active_id,
                ..
            } if *active_id == display_session_id
        )
    }

    pub(crate) fn reserve_display(
        &self,
        display_session_id: u64,
    ) -> Result<RecoveryPhraseDisplayReservation, crate::RuntimeDiagnosticErrorClass> {
        let mut state = self
            .display
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class()
            })?;
        let current = std::mem::take(&mut *state);
        match current {
            RecoveryPhraseDisplayState::Available(slot)
                if slot.session.display_session_id == display_session_id =>
            {
                let reservation_id = self.allocate_display_id();
                *state = RecoveryPhraseDisplayState::Reserved {
                    display_session_id,
                    reservation_id,
                };
                Ok(RecoveryPhraseDisplayReservation {
                    reservation_id,
                    slot,
                })
            }
            RecoveryPhraseDisplayState::Available(slot) => {
                *state = RecoveryPhraseDisplayState::Available(slot);
                Err(crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_DISPLAY_SESSION_MISMATCH)
            }
            reserved @ RecoveryPhraseDisplayState::Reserved { .. } => {
                *state = reserved;
                Err(
                    crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable
                        .diagnostic_class(),
                )
            }
            RecoveryPhraseDisplayState::Empty => {
                Err(crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_DISPLAY_SESSION_REQUIRED)
            }
        }
    }

    pub(crate) fn validate_display_reservation(
        &self,
        reservation: &RecoveryPhraseDisplayReservation,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let state = self
            .display
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class()
            })?;
        if reservation_matches(&state, reservation) {
            Ok(())
        } else {
            Err(crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class())
        }
    }

    pub(crate) fn restore_display(
        &self,
        reservation: RecoveryPhraseDisplayReservation,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut state = self
            .display
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class()
            })?;
        if !reservation_matches(&state, &reservation) {
            return Err(
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class(),
            );
        }
        *state = RecoveryPhraseDisplayState::Available(reservation.slot);
        Ok(())
    }

    pub(crate) fn consume_display(
        &self,
        reservation: RecoveryPhraseDisplayReservation,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut state = self
            .display
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class()
            })?;
        if !reservation_matches(&state, &reservation) {
            return Err(
                crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable.diagnostic_class(),
            );
        }
        *state = RecoveryPhraseDisplayState::Empty;
        Ok(())
    }

    pub fn reset_display(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.reset_display_state()
            .map_err(|refusal| refusal.diagnostic_class())
    }

    fn reset_display_state(&self) -> Result<(), crate::SyncGateRefusal> {
        let (mut state, was_poisoned) = match self.display.lock() {
            Ok(state) => (state, false),
            Err(poisoned) => (poisoned.into_inner(), true),
        };
        self.reveal_proof_epoch.fetch_add(1, Ordering::SeqCst);
        *state = RecoveryPhraseDisplayState::Empty;
        drop(state);
        self.display.clear_poison();
        if was_poisoned {
            Err(crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable)
        } else {
            Ok(())
        }
    }

    #[cfg(feature = "test-support")]
    pub fn prepare_proof_session_for_test(
        &self,
        vault_lineage_id: String,
        display_session_id: u64,
        confirmed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.prepare_proof_session(vault_lineage_id, display_session_id, confirmed_at_unix_ms)
    }

    pub(crate) fn prepare_proof_session(
        &self,
        vault_lineage_id: String,
        display_session_id: u64,
        confirmed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut proof = self
            .proof
            .lock()
            .map_err(|std::sync::PoisonError { .. }| PROOF_UNAVAILABLE)?;
        proof.pending = Some(RecoveryPhraseProofSession {
            vault_lineage_id,
            display_session_id,
            proof_nonce: random_recovery_proof_nonce(),
            confirmed_at_unix_ms,
        });
        Ok(())
    }

    pub(crate) fn clear_pending_proof_for_display(&self, display_session_id: u64) {
        let Ok(mut proof) = self.lock_proof_for_cleanup(PROOF_UNAVAILABLE) else {
            return;
        };
        if proof
            .pending
            .as_ref()
            .is_some_and(|session| session.display_session_id == display_session_id)
        {
            proof.pending = None;
        }
    }

    pub fn reset_proof(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.reset_proof_state()
            .map_err(|refusal| refusal.diagnostic_class())
    }

    fn reset_proof_state(&self) -> Result<(), crate::SyncGateRefusal> {
        let (mut proof, was_poisoned) = match self.proof.lock() {
            Ok(proof) => (proof, false),
            Err(poisoned) => (poisoned.into_inner(), true),
        };
        *proof = RecoveryPhraseProofState::default();
        drop(proof);
        self.proof.clear_poison();
        if was_poisoned {
            Err(crate::SyncGateRefusal::RuntimeRecoveryProofUnavailable)
        } else {
            Ok(())
        }
    }

    pub fn reset_after_provider_loss(&self) -> Result<(), crate::SyncGateRefusal> {
        let proof_error = self.reset_proof_state().err();
        let display_error = self.reset_display_state().err();
        proof_error.or(display_error).map_or(Ok(()), Err)
    }

    #[cfg(feature = "test-support")]
    pub fn active_display_session_id_for_test(&self) -> Option<u64> {
        let state = self
            .display
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &*state {
            RecoveryPhraseDisplayState::Empty => None,
            RecoveryPhraseDisplayState::Available(slot) => Some(slot.session.display_session_id),
            RecoveryPhraseDisplayState::Reserved {
                display_session_id, ..
            } => Some(*display_session_id),
        }
    }

    #[cfg(feature = "test-support")]
    pub fn display_mutex_available_for_test(&self) -> bool {
        self.display.try_lock().is_ok()
    }

    #[cfg(feature = "test-support")]
    pub fn poison_display_for_test(&self) {
        let _guard = self.display.lock().expect("display state should lock");
        panic!("poison recovery display registry");
    }

    #[cfg(feature = "test-support")]
    pub fn poison_proof_for_test(&self) {
        let _guard = self.proof.lock().expect("proof state should lock");
        panic!("poison recovery proof registry");
    }

    #[cfg(feature = "test-support")]
    pub fn invalidate_display_for_test(&self) {
        *self.display.lock().expect("display state should lock") =
            RecoveryPhraseDisplayState::Empty;
    }

    #[cfg(feature = "test-support")]
    pub fn has_pending_proof_for_test(&self) -> bool {
        self.proof
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pending
            .is_some()
    }
}

fn reservation_matches(
    state: &RecoveryPhraseDisplayState,
    reservation: &RecoveryPhraseDisplayReservation,
) -> bool {
    matches!(
        state,
        RecoveryPhraseDisplayState::Reserved {
            display_session_id,
            reservation_id,
        } if *display_session_id == reservation.slot.session.display_session_id
            && *reservation_id == reservation.reservation_id
    )
}

fn random_recovery_proof_nonce() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn random_reveal_proof_runtime_nonce() -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

pub(crate) use facets_runtime_foundation::runtime_foundation::fresh_proof_contracts::FreshProofRequired;
