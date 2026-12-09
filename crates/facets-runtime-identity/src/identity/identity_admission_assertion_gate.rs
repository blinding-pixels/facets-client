pub use facets_runtime_foundation::AdmittedParticipantIdentityVerdict;
use std::collections::BTreeMap;

use facets_store::{
    StoreError, SyncMemberState, SyncParticipantAuthority, SyncStreamAuthorityState,
};
use facets_sync::RelayClientError;

use crate::{
    identity::{
        clerk_jwks_trust::{
            identity_assertion_verification_diagnostic, verify_archived_identity_assertion,
            ArchivedIdentityAssertionVerificationError,
        },
        identity_assertion_publication::{
            record_identity_assertion_acquisition_failure, RuntimeIdentityAssertionPublicationError,
        },
    },
    SecurityFailureCode, SyncGateRefusal,
};

const RECEIVE_OPERATION: &str = "mls-artifact-receive";

#[derive(Clone)]
enum PublishedAccountBindingKey {
    Verified(Vec<u8>),
    Rejected(AdmittedParticipantIdentityVerdict),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParticipantAssertionRequirement {
    Required,
    MismatchOnly,
    NotVerified,
}

fn participant_is_active(participant: &SyncParticipantAuthority) -> bool {
    matches!(participant.member_state, SyncMemberState::Active)
}

fn participant_is_becoming_active(
    current_authority: &SyncStreamAuthorityState,
    participant: &SyncParticipantAuthority,
) -> bool {
    participant_is_active(participant)
        && !current_authority.participants.iter().any(|recorded| {
            recorded.participant_id == participant.participant_id && participant_is_active(recorded)
        })
}

fn participant_assertion_requirement(
    current_authority: Option<&SyncStreamAuthorityState>,
    participant: &SyncParticipantAuthority,
) -> ParticipantAssertionRequirement {
    match current_authority {
        Some(current_authority) => {
            match participant_is_becoming_active(current_authority, participant) {
                true => ParticipantAssertionRequirement::Required,
                false => ParticipantAssertionRequirement::NotVerified,
            }
        }
        None => match participant_is_active(participant) {
            true => ParticipantAssertionRequirement::Required,
            false => ParticipantAssertionRequirement::MismatchOnly,
        },
    }
}

impl<H: crate::identity::IdentityRuntimeHost + ?Sized> crate::identity::RuntimeIdentity<'_, H> {
    pub fn verify_admitted_participants_against_published_assertions(
        &self,
        current_authority: &SyncStreamAuthorityState,
        next_authority: &SyncStreamAuthorityState,
    ) -> Result<AdmittedParticipantIdentityVerdict, StoreError> {
        self.verify_participants_against_published_assertions(
            Some(current_authority),
            next_authority.participants.iter(),
        )
    }

    pub fn verify_bootstrapped_participants_against_published_assertions(
        &self,
        bootstrapped_authority: &SyncStreamAuthorityState,
    ) -> Result<AdmittedParticipantIdentityVerdict, StoreError> {
        self.verify_participants_against_published_assertions(
            None,
            bootstrapped_authority.participants.iter(),
        )
    }

    fn verify_participants_against_published_assertions<'authority>(
        &self,
        current_authority: Option<&SyncStreamAuthorityState>,
        participants: impl Iterator<Item = &'authority SyncParticipantAuthority>,
    ) -> Result<AdmittedParticipantIdentityVerdict, StoreError> {
        let mut resolved_account_keys: BTreeMap<String, PublishedAccountBindingKey> = self
            .local_account_binding_key()?
            .into_iter()
            .map(|(account_subject, account_binding_key)| {
                (
                    account_subject,
                    PublishedAccountBindingKey::Verified(account_binding_key),
                )
            })
            .collect();
        for participant in participants {
            let requirement = participant_assertion_requirement(current_authority, participant);
            if matches!(requirement, ParticipantAssertionRequirement::NotVerified) {
                continue;
            }
            let resolved = match resolved_account_keys.get(&participant.account_subject) {
                Some(resolved) => resolved.clone(),
                None => {
                    let resolved = self.published_account_binding_key(
                        &participant.account_subject,
                        current_authority.is_none(),
                    )?;
                    resolved_account_keys
                        .insert(participant.account_subject.clone(), resolved.clone());
                    resolved
                }
            };
            match resolved {
                PublishedAccountBindingKey::Rejected(verdict) => {
                    if matches!(requirement, ParticipantAssertionRequirement::Required) {
                        return Ok(verdict);
                    }
                }
                PublishedAccountBindingKey::Verified(account_binding_key) => {
                    if account_binding_key != participant.account_binding_public_key {
                        return Ok(AdmittedParticipantIdentityVerdict::AccountKeyMismatch);
                    }
                }
            }
        }
        Ok(AdmittedParticipantIdentityVerdict::Verified)
    }

    fn local_account_binding_key(&self) -> Result<Option<(String, Vec<u8>)>, StoreError> {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(None);
        };
        let account_binding_key = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            store
                .as_mut()
                .load_account_authority_binding_public_key(&binding.account_id)?
        };
        Ok(
            account_binding_key
                .map(|account_binding_key| (binding.account_id, account_binding_key)),
        )
    }

    fn published_account_binding_key(
        &self,
        account_subject: &str,
        record_trust: bool,
    ) -> Result<PublishedAccountBindingKey, StoreError> {
        let assertion_bytes =
            match self.countersigned_identity_assertion_bytes_for_runtime(account_subject) {
                Ok(assertion_bytes) => assertion_bytes,
                Err(RuntimeIdentityAssertionPublicationError::<RelayClientError>::Store(error)) => {
                    return Err(error);
                }
                Err(error) => {
                    record_identity_assertion_acquisition_failure(
                        self,
                        RECEIVE_OPERATION,
                        crate::RuntimeDiagnosticStage::ADMITTED_PARTICIPANT_ASSERTION,
                        &error,
                    );
                    return Ok(PublishedAccountBindingKey::Rejected(
                        match error.refusal() {
                            SyncGateRefusal::Security(
                                SecurityFailureCode::IdentityAssertionRequired,
                            ) => AdmittedParticipantIdentityVerdict::AssertionMissing,
                            SyncGateRefusal::Security(
                                SecurityFailureCode::IdentityAssertionInvalid,
                            ) => AdmittedParticipantIdentityVerdict::AssertionInvalid,
                            _ => AdmittedParticipantIdentityVerdict::AssertionUnavailable,
                        },
                    ));
                }
            };
        let trust_owner_binding = record_trust.then(|| self.authority.required_account_binding());
        let verification = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let verification =
                verify_archived_identity_assertion(store.as_mut(), &assertion_bytes, None);
            if let (Ok(verified), Some(Ok(binding))) = (verification.as_ref(), trust_owner_binding)
            {
                if verified.facets_account_id == account_subject {
                    store
                        .introduce_or_confirm_trust_pin(facets_store::NewTrustPin {
                            entry_id: format!(
                                "joined-space-member:{account_subject}:{}",
                                verified.assertion_digest_sha256_base64url
                            ),
                            owner_account_subject: binding.account_id,
                            subject_account_id: account_subject.to_string(),
                            subject_clerk_subject_id: verified.clerk_subject_id.clone(),
                            account_binding_public_key: verified.account_binding_public_key.clone(),
                            authority_generation: verified.authority_generation,
                            trust_source: facets_store::TrustPinSource::ProviderAsserted,
                            provenance: facets_store::TrustPinProvenance {
                                timestamp_unix_ms: facets_clock_entropy::positive_unix_time_ms()
                                    .unwrap_or(1),
                                originating_flow: "joined-space-member".to_string(),
                                evidence_artifact: assertion_bytes.clone(),
                            },
                        })
                        .map_err(crate::identity::member_profile::trust_pin_store_error)?;
                }
            }
            verification
        };
        let verified = match verification {
            Ok(verified) => verified,
            Err(ArchivedIdentityAssertionVerificationError::Store(error)) => return Err(error),
            Err(error) => {
                let (error_class, retryable) = identity_assertion_verification_diagnostic(&error);
                self.diagnostics.record_runtime_local_failure(
                    RECEIVE_OPERATION,
                    crate::RuntimeDiagnosticStage::ADMITTED_PARTICIPANT_ASSERTION,
                    error_class,
                    retryable,
                );
                return Ok(PublishedAccountBindingKey::Rejected(if retryable {
                    AdmittedParticipantIdentityVerdict::AssertionUnavailable
                } else {
                    AdmittedParticipantIdentityVerdict::AssertionInvalid
                }));
            }
        };
        if verified.facets_account_id != account_subject {
            return Ok(PublishedAccountBindingKey::Rejected(
                AdmittedParticipantIdentityVerdict::AssertionInvalid,
            ));
        }
        Ok(PublishedAccountBindingKey::Verified(
            verified.account_binding_public_key,
        ))
    }
}
