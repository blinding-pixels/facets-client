#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RuntimeFreshProofPurpose {
    RecoveryPhraseReveal,
    DeleteSpace {
        account_id: String,
        device_id: String,
        vault_id: String,
        space_id: facets_sync::SpaceId,
        client_mutation_id: String,
    },
    DeleteAccount {
        account_id: String,
        device_id: String,
        vault_id: String,
        client_mutation_id: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct RuntimeFreshProofChallenge {
    purpose: RuntimeFreshProofPurpose,
    epoch: ([u8; 16], u64),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RuntimeRecoveryPhraseFreshProof {
    purpose: RuntimeFreshProofPurpose,
    source: &'static str,
    reveal_proof_runtime_nonce: Option<[u8; 16]>,
    reveal_proof_epoch: Option<u64>,
}

impl RuntimeRecoveryPhraseFreshProof {
    pub fn verified_platform_unlock_key(
        (reveal_proof_runtime_nonce, reveal_proof_epoch): ([u8; 16], u64),
    ) -> Self {
        Self {
            purpose: RuntimeFreshProofPurpose::RecoveryPhraseReveal,
            source: "platform-unlock-key",
            reveal_proof_runtime_nonce: Some(reveal_proof_runtime_nonce),
            reveal_proof_epoch: Some(reveal_proof_epoch),
        }
    }

    pub fn verified_recovery_phrase(
        (reveal_proof_runtime_nonce, reveal_proof_epoch): ([u8; 16], u64),
    ) -> Self {
        Self {
            purpose: RuntimeFreshProofPurpose::RecoveryPhraseReveal,
            source: "recovery-phrase",
            reveal_proof_runtime_nonce: Some(reveal_proof_runtime_nonce),
            reveal_proof_epoch: Some(reveal_proof_epoch),
        }
    }

    pub fn with_verified_fresh_proof_purpose(mut self, purpose: RuntimeFreshProofPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    pub fn authorizes(&self, purpose: &RuntimeFreshProofPurpose) -> bool {
        &self.purpose == purpose
    }

    pub fn source(&self) -> &'static str {
        self.source
    }

    pub fn is_current_for_epoch(
        &self,
        (reveal_proof_runtime_nonce, reveal_proof_epoch): ([u8; 16], u64),
    ) -> bool {
        self.source == "test"
            || (self.reveal_proof_runtime_nonce == Some(reveal_proof_runtime_nonce)
                && self.reveal_proof_epoch == Some(reveal_proof_epoch))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_only() -> Self {
        Self {
            purpose: RuntimeFreshProofPurpose::RecoveryPhraseReveal,
            source: "test",
            reveal_proof_runtime_nonce: None,
            reveal_proof_epoch: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreshProofRequired;

impl From<FreshProofRequired> for crate::SyncGateRefusal {
    fn from(_: FreshProofRequired) -> Self {
        Self::Security(crate::SecurityFailureCode::FreshProofRequired)
    }
}
impl RuntimeFreshProofChallenge {
    pub fn for_fresh_proof_purpose(
        purpose: RuntimeFreshProofPurpose,
        epoch: ([u8; 16], u64),
    ) -> Self {
        Self { purpose, epoch }
    }
    pub fn into_fresh_proof_inputs(self) -> (RuntimeFreshProofPurpose, ([u8; 16], u64)) {
        (self.purpose, self.epoch)
    }
}

#[cfg(feature = "test-support")]
impl RuntimeFreshProofChallenge {
    pub fn test_support_fresh_proof_purpose_mut(&mut self) -> &mut RuntimeFreshProofPurpose {
        &mut self.purpose
    }
}
