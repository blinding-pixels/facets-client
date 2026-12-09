use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::{ProfileKey, VerifiedIdentityAssertion};
use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::{
    identity_assertion_verification_diagnostic, ArchivedIdentityAssertionVerificationError,
};
use facets_runtime_foundation::{
    AccountRecordContents, Base64Failure, Base64FailureSite, JsonFailureSite, ProfileContents,
};
use facets_store::{
    MemberProfile, NewTrustPin, TrustPinProvenance, TrustPinSource, TrustPinWriteOutcome,
};
use facets_sync::relay::transport::account_sealed_record::AccountSealedRecord;

use crate::identity::{IdentityRuntimeHost, RuntimeIdentity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberProfileRefusal {
    SealedTextUnreadable(Base64Failure),
    Unopenable(facets_crypto::AccountSealedRecordError),
    ContentsUnreadable(serde_json::error::Category),
    IdentityMissing,
    AssertionTextUnreadable(Base64Failure),
    IdentityUnverified(ArchivedIdentityAssertionVerificationError),
    OtherAccount,
    SignatureInvalid(facets_crypto::AccountSealedRecordError),
}

impl MemberProfileRefusal {
    pub fn diagnostic(&self) -> (crate::RuntimeDiagnosticErrorClass, bool) {
        match self {
            Self::SealedTextUnreadable(failure) => (
                Base64FailureSite::MemberProfileSealedTextBase64.class(*failure),
                false,
            ),
            Self::Unopenable(error) => (
                facets_runtime_foundation::account_sealed_record_error_diagnostic_class(*error),
                false,
            ),
            Self::ContentsUnreadable(category) => (
                JsonFailureSite::MemberProfileContentsDecodeJson.class(*category),
                false,
            ),
            Self::IdentityMissing => (
                crate::RuntimeDiagnosticErrorClass::MEMBER_PROFILE_IDENTITY_MISSING,
                false,
            ),
            Self::AssertionTextUnreadable(failure) => (
                Base64FailureSite::MemberProfileAssertionBase64.class(*failure),
                false,
            ),
            Self::IdentityUnverified(error) => identity_assertion_verification_diagnostic(error),
            Self::OtherAccount => (
                crate::RuntimeDiagnosticErrorClass::MEMBER_PROFILE_OTHER_ACCOUNT,
                false,
            ),
            Self::SignatureInvalid(error) => (
                facets_runtime_foundation::account_sealed_record_error_diagnostic_class(*error),
                false,
            ),
        }
    }
}

pub fn open_member_profile(
    record: &AccountSealedRecord,
    profile_key: &ProfileKey,
    account_subject: &str,
    verify_identity: impl FnOnce(
        &[u8],
    ) -> Result<
        VerifiedIdentityAssertion,
        ArchivedIdentityAssertionVerificationError,
    >,
) -> Result<(VerifiedIdentityAssertion, ProfileContents, Vec<u8>), MemberProfileRefusal> {
    let sealed = STANDARD
        .decode(&record.sealed_record_base64)
        .map_err(|error| MemberProfileRefusal::SealedTextUnreadable((&error).into()))?;
    let opened = facets_crypto::open_profile_record(profile_key, record.revision, &sealed)
        .map_err(MemberProfileRefusal::Unopenable)?;
    let contents = ProfileContents::decode(opened.unverified_contents())
        .map_err(|error| MemberProfileRefusal::ContentsUnreadable(error.classify()))?;
    let assertion = STANDARD
        .decode(
            &contents
                .identity
                .as_ref()
                .ok_or(MemberProfileRefusal::IdentityMissing)?
                .assertion_base64,
        )
        .map_err(|error| MemberProfileRefusal::AssertionTextUnreadable((&error).into()))?;
    let identity = verify_identity(&assertion).map_err(MemberProfileRefusal::IdentityUnverified)?;
    if identity.facets_account_id != account_subject {
        return Err(MemberProfileRefusal::OtherAccount);
    }
    opened
        .verified_contents(&identity.account_binding_public_key)
        .map_err(MemberProfileRefusal::SignatureInvalid)?;
    Ok((identity, contents, assertion))
}

pub fn trust_pin_store_error(error: facets_store::TrustPinStoreError) -> facets_store::StoreError {
    match error {
        facets_store::TrustPinStoreError::Store(error) => error,
        _ => facets_store::StoreError::InvalidTrustPinState,
    }
}

impl<H: IdentityRuntimeHost + ?Sized> RuntimeIdentity<'_, H> {
    pub fn note_space_opened(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport {
        let state = self.authority.state();
        match self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| store.mark_space_member_profiles_due(space_id))
        {
            Ok(()) => crate::runtime_foundation::command_status::RuntimeCommandReport::applied(state),
            Err(error) => crate::runtime_foundation::command_status::RuntimeCommandReport::unavailable(
                state,
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error),
            ),
        }
    }

    pub async fn fetch_member_profiles(
        &self,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, facets_sync::RelayClientError> {
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(Vec::new());
        };
        let Some(config) = self.host.configured_sessionless_relay_config()? else {
            return Ok(Vec::new());
        };
        let due = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                store.member_profiles_to_fetch(
                    &binding.account_id,
                    now_unix_ms.saturating_sub(facets_store::MEMBER_PROFILE_REFRESH_MS),
                )
            });
        let Ok(due) = due else {
            return Ok(Vec::new());
        };
        let mut client = self.host.configured_relay_http_client(config)?;
        let mut changed = Vec::new();
        for person in due {
            let key = match ProfileKey::from_bytes(&person.profile_key) {
                Ok(key) => key,
                Err(std::array::TryFromSliceError { .. }) => {
                    self.diagnostics.record_runtime_local_failure(
                        "member-profile",
                        crate::RuntimeDiagnosticStage::MEMBER_PROFILE_FETCH,
                        crate::RuntimeDiagnosticErrorClass::MEMBER_PROFILE_KEY_INVALID,
                        false,
                    );
                    continue;
                }
            };
            if let Some(record) = client.load_profile_record_async(&key.locator()).await? {
                if self.accept_member_profile(
                    &binding.account_id,
                    &person.account_subject,
                    &key,
                    &record,
                    now_unix_ms,
                ) {
                    changed.push(person.account_subject);
                }
            }
        }
        Ok(changed)
    }

    fn accept_member_profile(
        &self,
        own_account_subject: &str,
        account_subject: &str,
        key: &ProfileKey,
        record: &AccountSealedRecord,
        now_unix_ms: u64,
    ) -> bool {
        let record_failure = |class, retryable| {
            self.diagnostics.record_runtime_local_failure(
                "member-profile",
                crate::RuntimeDiagnosticStage::MEMBER_PROFILE_FETCH,
                class,
                retryable,
            );
        };
        let refused = |(class, retryable)| {
            record_failure(class, retryable);
            false
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
        else {
            return false;
        };
        let opened = open_member_profile(record, key, account_subject, |assertion| {
            crate::identity::clerk_jwks_trust::verify_archived_identity_assertion(
                store.as_mut(),
                assertion,
                None,
            )
        });
        let (identity, contents, assertion) = match opened {
            Ok(opened) => opened,
            Err(refusal) => return refused(refusal.diagnostic()),
        };
        let pin = NewTrustPin {
            entry_id: format!(
                "member-profile:{account_subject}:{}",
                identity.assertion_digest_sha256_base64url
            ),
            owner_account_subject: own_account_subject.to_string(),
            subject_account_id: account_subject.to_string(),
            subject_clerk_subject_id: identity.clerk_subject_id.clone(),
            account_binding_public_key: identity.account_binding_public_key.clone(),
            authority_generation: identity.authority_generation,
            trust_source: TrustPinSource::ProviderAsserted,
            provenance: TrustPinProvenance {
                timestamp_unix_ms: now_unix_ms,
                originating_flow: "member-profile-fetch".to_string(),
                evidence_artifact: assertion,
            },
        };
        match store.introduce_or_confirm_trust_pin(pin) {
            Ok(TrustPinWriteOutcome::ConflictQuarantined { .. }) => {
                drop(store);
                return refused((
                    crate::RuntimeDiagnosticErrorClass::MEMBER_PROFILE_TRUST_PIN_CONFLICT,
                    false,
                ));
            }
            Ok(_) => {}
            Err(error) => {
                drop(store);
                return refused(
                    facets_runtime_foundation::security_trust_pin_store_diagnostic(&error),
                );
            }
        }
        let display_name = contents.name.as_ref().and_then(|name| {
            crate::identity::member_presentation::member_display_name_from_profile(
                Some(&name.value.first_name),
                Some(&name.value.last_name),
            )
        });
        let picture_jpeg = match contents
            .picture
            .and_then(|picture| picture.value)
            .map(|picture| STANDARD.decode(picture))
        {
            None => None,
            Some(Ok(jpeg)) => Some(jpeg)
                .filter(|jpeg| facets_sync::account_picture::account_picture_jpeg_is_valid(jpeg)),
            Some(Err(error)) => {
                record_failure(
                    Base64FailureSite::MemberProfilePictureBase64.class(&error),
                    false,
                );
                None
            }
        };
        store
            .save_member_profile(
                MemberProfile {
                    account_subject: account_subject.to_string(),
                    revision: record.revision,
                    authority_generation: identity.authority_generation,
                    account_binding_public_key: identity.account_binding_public_key,
                    display_name: display_name.map(|name| name.as_str().to_string()),
                    picture_jpeg,
                    verified_email: identity.verified_email,
                    wake_address: contents.wake_address.map(|address| address.value).filter(
                        |address| {
                            facets_sync::relay::transport::push_wake::push_wake_address_is_valid(
                                address,
                            )
                        },
                    ),
                },
                now_unix_ms,
            )
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facets_crypto::{AccountSealedRecordError, AccountSealedRecordKind, LocalRootSecret};
    use facets_runtime_foundation::{ProfileIdentity, ProfileName, Stamped};

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("root")
    }

    fn unverified() -> ArchivedIdentityAssertionVerificationError {
        ArchivedIdentityAssertionVerificationError::Verification(
            facets_crypto::IdentityAssertionVerificationError::VerifyCounterHeaderInvalidToken,
        )
    }

    fn identity(account: &str, root: &LocalRootSecret) -> VerifiedIdentityAssertion {
        VerifiedIdentityAssertion {
            facets_account_id: account.to_string(),
            clerk_subject_id: format!("clerk-{account}"),
            account_binding_public_key: facets_crypto::account_binding_public_key_bytes(root),
            invite_inbox_public_key: Vec::new(),
            authority_generation: 1,
            verified_email: format!("{account}@example.com"),
            assertion_digest_sha256_base64url: "A".repeat(43),
        }
    }

    fn profile_of(root: &LocalRootSecret, first_name: &str) -> AccountSealedRecord {
        let contents = ProfileContents {
            name: Some(Stamped {
                updated_at_unix_ms: 1,
                value: ProfileName {
                    first_name: first_name.to_string(),
                    last_name: String::new(),
                },
            }),
            identity: Some(ProfileIdentity {
                authority_generation: 1,
                assertion_base64: STANDARD.encode(first_name),
            }),
            ..ProfileContents::default()
        };
        let sealed = facets_crypto::seal_account_record(
            root,
            AccountSealedRecordKind::Profile,
            3,
            &contents.encode().expect("encode"),
        )
        .expect("seal");
        AccountSealedRecord {
            revision: 3,
            sealed_record_base64: STANDARD.encode(sealed),
        }
    }

    #[test]
    fn a_profile_opens_only_as_the_account_whose_key_and_signature_it_carries() {
        let (alice, mallory) = (root(3), root(9));
        let alice_key = ProfileKey::of_account(&alice);
        let opened = open_member_profile(&profile_of(&alice, "Alice"), &alice_key, "alice", |_| {
            Ok(identity("alice", &alice))
        })
        .expect("alice's own profile opens");
        assert_eq!(opened.0.facets_account_id, "alice");
        assert_eq!(
            opened.1.name.map(|name| name.value.first_name),
            Some("Alice".to_string())
        );
        assert_eq!(
            open_member_profile(
                &profile_of(&mallory, "Mallory"),
                &alice_key,
                "alice",
                |_| { Ok(identity("alice", &alice)) }
            )
            .err(),
            Some(MemberProfileRefusal::Unopenable(
                AccountSealedRecordError::OpenRefused
            )),
            "another account's profile served at alice's locator does not open"
        );
        assert_eq!(
            open_member_profile(&profile_of(&alice, "Alice"), &alice_key, "alice", |_| {
                Ok(identity("mallory", &mallory))
            })
            .err(),
            Some(MemberProfileRefusal::OtherAccount)
        );
        assert_eq!(
            open_member_profile(&profile_of(&alice, "Alice"), &alice_key, "alice", |_| {
                Ok(identity("alice", &mallory))
            })
            .err(),
            Some(MemberProfileRefusal::SignatureInvalid(
                AccountSealedRecordError::SignatureInvalid(
                    facets_crypto::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
                )
            )),
            "evidence naming alice with another key does not verify alice's signature"
        );
        assert_eq!(
            open_member_profile(&profile_of(&alice, "Alice"), &alice_key, "alice", |_| Err(
                unverified()
            ))
            .err(),
            Some(MemberProfileRefusal::IdentityUnverified(unverified()))
        );
        let mut altered = profile_of(&alice, "Alice");
        altered.revision = 4;
        assert_eq!(
            open_member_profile(&altered, &alice_key, "alice", |_| Ok(identity(
                "alice", &alice
            )))
            .err(),
            Some(MemberProfileRefusal::Unopenable(
                AccountSealedRecordError::OpenRefused
            )),
            "a profile replayed under another revision does not open"
        );
    }
}
