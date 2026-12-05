use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use facets_crypto::{
    account_public_key_commitment, device_public_key_commitment, sign_cloud_session_refresh_proof,
    sign_sync_link_challenge_response, CloudSessionRefreshProofPayload,
    SyncLinkChallengeResponsePayload, CLOUD_SESSION_REFRESH_PROOF_PAYLOAD_TYPE,
    CLOUD_SESSION_REFRESH_PROOF_VERSION, SYNC_LINK_CHALLENGE_RESPONSE_VERSION,
};
use rand_core::{OsRng, RngCore};

use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::RuntimeSyncStartError;

const DEFAULT_SYNC_LINK_BASE_URL: &str = "https://account.getfacets.app/link";
const SYNC_LINK_TTL_MS: u64 = 10 * 60 * 1_000;

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn create_sync_link_challenge(
        &self,
        website_base_url: Option<&str>,
        prefill_email: Option<&str>,
        callback: crate::RuntimeSyncLinkCallback,
    ) -> Result<crate::RuntimeSyncLinkChallenge, RuntimeCommandReport> {
        let record = self.require_sync_link_account_record()?;
        let account_public_key = record.binding_public_key_base64.clone().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::BINDING_STATEMENT_REQUIRED,
            )
        })?;
        let now_unix_ms = facets_sync::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })?;
        let link_challenge_id = format!("link_{}", random_url_token(18));
        let challenge_nonce = random_url_token(32);
        let short_code = random_short_code();
        let base_url = trusted_sync_link_base_url(website_base_url)?;
        let expires_at_unix_ms = now_unix_ms.saturating_add(SYNC_LINK_TTL_MS);
        let website_url = sync_link_url(
            base_url,
            &SyncLinkUrlParts {
                callback,
                challenge_id: &link_challenge_id,
                short_code: &short_code,
                nonce: &challenge_nonce,
                facets_account_id: &record.facets_account_id,
                device_id: &record.device_id,
                account_public_key: &account_public_key,
                account_public_key_commitment: &account_public_key_commitment(&account_public_key),
                device_public_key_commitment: &device_public_key_commitment(
                    &record.device_id,
                    &account_public_key,
                ),
                expires_at_unix_ms,
            },
            prefill_email,
        );
        self.sync_link_callback_proof
            .begin(&link_challenge_id, &website_url, expires_at_unix_ms)
            .map_err(|reason| RuntimeCommandReport::unavailable(self.authority.state(), reason))?;

        Ok(crate::RuntimeSyncLinkChallenge {
            link_challenge_id,
            facets_account_id: record.facets_account_id.clone(),
            device_id: record.device_id.clone(),
            account_public_key: account_public_key.clone(),
            account_public_key_commitment: account_public_key_commitment(&account_public_key),
            device_public_key_commitment: device_public_key_commitment(
                &record.device_id,
                &account_public_key,
            ),
            challenge_nonce,
            callback_uri: callback.uri().to_string(),
            short_code,
            website_url,
            expires_at_unix_ms,
        })
    }

    pub fn prepare_link_countersignature_request(
        &self,
        link_challenge_id: &str,
        backend_acknowledgement: &str,
    ) -> Result<crate::RuntimeLinkCountersignatureRequest, RuntimeCommandReport> {
        let state = self.authority.state();
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| RuntimeCommandReport::unavailable(state, error.diagnostic_class()))?;
        let acknowledgement =
            decoded_link_acknowledgement(self.diagnostics, backend_acknowledgement).ok_or_else(
                || {
                    RuntimeCommandReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::SYNC_LINK_ACKNOWLEDGEMENT_INVALID,
                    )
                },
            )?;
        if acknowledgement.link_challenge_id != link_challenge_id
            || acknowledgement.facets_account_id != binding.account_id
            || acknowledgement.device_id != binding.device_id
        {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYNC_LINK_ACKNOWLEDGEMENT_INVALID,
            ));
        }
        let verified_clerk_subject_id =
            self.verified_sync_link_callback_subject(link_challenge_id)?;
        if acknowledgement.clerk_user_id != verified_clerk_subject_id {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYNC_LINK_SUBJECT_MISMATCH,
            ));
        }
        self.prepare_link_countersignature_request_for_clerk_subject(
            link_challenge_id,
            &verified_clerk_subject_id,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_prepare_link_countersignature_request(
        &self,
        link_challenge_id: &str,
        clerk_subject_id: &str,
    ) -> Result<crate::RuntimeLinkCountersignatureRequest, RuntimeCommandReport> {
        self.prepare_link_countersignature_request_for_clerk_subject(
            link_challenge_id,
            clerk_subject_id,
        )
    }

    fn prepare_link_countersignature_request_for_clerk_subject(
        &self,
        link_challenge_id: &str,
        clerk_subject_id: &str,
    ) -> Result<crate::RuntimeLinkCountersignatureRequest, RuntimeCommandReport> {
        let state = self.authority.state();
        if link_challenge_id.trim().is_empty() || clerk_subject_id.trim().is_empty() {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYNC_LINK_ACKNOWLEDGEMENT_INVALID,
            ));
        }
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| RuntimeCommandReport::unavailable(state, error.diagnostic_class()))?;
        let authority_generation =
            self.current_account_authority_generation_for_link(&binding.account_id)?;
        let pending = self.pending_link_countersignature_request(
            &binding.account_id,
            &binding.device_id,
            link_challenge_id,
            clerk_subject_id,
            authority_generation,
        )?;
        let self_signed = match self.with_host_local_root(|local_root| {
            facets_crypto::issue_self_signed_identity_assertion(
                local_root,
                facets_crypto::IdentityAssertionIssueRequest {
                    facets_account_id: binding.account_id.clone(),
                    clerk_subject_id: pending.clerk_subject_id.clone(),
                    authority_generation,
                    issued_at_unix_ms: pending.issued_at_unix_ms,
                },
            )
        }) {
            Ok(Ok(assertion)) => assertion,
            Ok(Err(error)) => {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::COUNTERSIGNATURE, facets_runtime_foundation::runtime_foundation::identity_verification_contracts::runtime_identity_assertion_verification_error_class(&error), false);
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                ));
            }
            Err(report) => return Err(report.into()),
        };
        let digest =
            facets_crypto::identity_assertion_digest_input(&self_signed).map_err(|error| {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::COUNTERSIGNATURE, facets_runtime_foundation::runtime_foundation::identity_verification_contracts::runtime_identity_assertion_verification_error_class(&error), false);
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                )
            })?;
        let (account_binding_public_key_sha256_base64url, invite_inbox_public_key) = self
            .with_host_local_root(|local_root| {
                (
                    facets_crypto::identity_assertion_account_binding_public_key_sha256_base64url(
                        &facets_crypto::account_binding_public_key_bytes(local_root),
                    ),
                    facets_crypto::invite_inbox_public_key_bytes(local_root),
                )
            })
            .map_err(RuntimeCommandReport::from)?;
        let invite_inbox_public_key_sha256_base64url =
            facets_crypto::identity_assertion_invite_inbox_public_key_sha256_base64url(
                &invite_inbox_public_key
                    .map_err(facets_crypto::IdentityAssertionVerificationError::from)
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::COUNTERSIGNATURE, facets_runtime_foundation::runtime_foundation::identity_verification_contracts::runtime_identity_assertion_verification_error_class(&error), false);
                        RuntimeCommandReport::unavailable(
                            state,
                            crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                        )
                    })?,
            );
        Ok(crate::RuntimeLinkCountersignatureRequest {
            schema_version:
                facets_sync::relay::transport::link::LINK_COUNTERSIGNATURE_REQUEST_SCHEMA_VERSION,
            facets_account_id: binding.account_id,
            clerk_subject_id: pending.clerk_subject_id,
            authority_generation,
            issued_at_unix_ms: pending.issued_at_unix_ms,
            assertion_digest_sha256_base64url: digest.digest_sha256_base64url,
            account_binding_public_key_sha256_base64url,
            invite_inbox_public_key_sha256_base64url,
        })
    }

    fn pending_link_countersignature_request(
        &self,
        account_subject: &str,
        device_id: &str,
        link_challenge_id: &str,
        clerk_subject_id: &str,
        authority_generation: u64,
    ) -> Result<facets_store::PendingLinkCountersignature, RuntimeCommandReport> {
        let state = self.authority.state();
        let issued_at_unix_ms = facets_sync::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        })?;
        let existing = store
            .ensure_identity_assertion_publication_intent(
                facets_store::NewIdentityAssertionPublicationIntent {
                    account_subject: account_subject.to_string(),
                    device_id: device_id.to_string(),
                },
            )
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_PUBLICATION_INTENT,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            })?
            .pending_countersignature
            .filter(|pending| {
                pending.link_challenge_id == link_challenge_id
                    && pending.clerk_subject_id == clerk_subject_id
                    && pending.authority_generation == authority_generation
            });
        if let Some(pending) = existing {
            return Ok(pending);
        }
        let pending = facets_store::PendingLinkCountersignature {
            link_challenge_id: link_challenge_id.to_string(),
            clerk_subject_id: clerk_subject_id.to_string(),
            authority_generation,
            issued_at_unix_ms,
            compact_jws_token: None,
        };
        store
            .record_pending_link_countersignature_request(account_subject, &pending)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_PENDING_REQUEST_WRITE,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                )
            })?;
        Ok(pending)
    }

    pub fn record_link_minted_countersignature(
        &self,
        link_challenge_id: &str,
        compact_jws_token: &str,
    ) -> Result<RuntimeCommandReport, RuntimeCommandReport> {
        let state = self.authority.state();
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| RuntimeCommandReport::unavailable(state, error.diagnostic_class()))?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        })?;
        let pending = store
            .load_identity_assertion_publication_state(&binding.account_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_PUBLICATION_STATE_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            })?
            .and_then(|publication| publication.pending_countersignature)
            .filter(|pending| {
                pending.link_challenge_id == link_challenge_id
                    && link_countersignature_claims_match_pending_request(
                        self.diagnostics,
                        compact_jws_token,
                        &binding.account_id,
                        pending,
                    )
            })
            .ok_or_else(|| {
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                )
            })?;
        drop(store);
        self.host
            .verify_link_countersignature(&facets_store::PendingLinkCountersignature {
                compact_jws_token: Some(compact_jws_token.trim().to_string()),
                ..pending
            })
            .map_err(|reason| RuntimeCommandReport::unavailable(state, reason))?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            )
        })?;
        store
            .record_link_minted_countersignature(
                &binding.account_id,
                link_challenge_id,
                compact_jws_token,
            )
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_COUNTERSIGNATURE_WRITE,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                )
            })?;
        Ok(RuntimeCommandReport::applied(state))
    }

    pub fn record_link_countersignature_unavailable(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "sync-link",
            crate::RuntimeDiagnosticStage::COUNTERSIGNATURE,
            reason,
            true,
        );
    }

    fn current_account_authority_generation_for_link(
        &self,
        account_subject: &str,
    ) -> Result<u64, RuntimeCommandReport> {
        let state = self.authority.state();
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        })?;
        store
            .load_account_authority_generation(account_subject)
            .map(|generation| generation.max(1))
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_AUTHORITY_GENERATION_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_AUTHORITY_REQUIRED,
                )
            })
    }

    pub fn sign_sync_link_acknowledgement(
        &self,
        link_challenge_id: &str,
        backend_acknowledgement: &str,
    ) -> Result<crate::RuntimeSignedSyncLinkResponse, RuntimeCommandReport> {
        if link_challenge_id.trim().is_empty() || backend_acknowledgement.trim().is_empty() {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::SYNC_LINK_ACKNOWLEDGEMENT_INVALID,
            ));
        }
        let _record = self.require_sync_link_account_record()?;
        let signed_at_unix_ms = facets_sync::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })?;
        let signed = match self.with_host_local_root(|local_root| {
            sign_sync_link_challenge_response(
                local_root,
                &SyncLinkChallengeResponsePayload {
                    response_version: SYNC_LINK_CHALLENGE_RESPONSE_VERSION,
                    link_challenge_id: link_challenge_id.to_string(),
                    backend_acknowledgement: backend_acknowledgement.to_string(),
                    signed_at_unix_ms,
                },
            )
        }) {
            Ok(Ok(signed)) => signed,
            Ok(Err(error)) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_CHALLENGE_SIGNATURE,
                    crate::JsonFailureSite::SecurityJson.class(error.classify()),
                    false,
                );

                return Err(RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::SYNC_LINK_SIGNATURE_UNAVAILABLE,
                ));
            }
            Err(report) => return Err(report.into()),
        };

        Ok(crate::RuntimeSignedSyncLinkResponse {
            response_version: signed.response_version,
            link_challenge_id: link_challenge_id.to_string(),
            signed_payload: signed.payload_base64,
            signature: signed.signature_base64,
            signed_at_unix_ms,
        })
    }

    pub fn sync_link_challenge_matches_current_authority(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
    ) -> Result<bool, RuntimeCommandReport> {
        let record = match self.require_sync_link_account_record() {
            Ok(record) => record,
            Err(report)
                if matches!(
                    report.reason,
                    Some(
                        crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED
                            | crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
                            | crate::RuntimeDiagnosticErrorClass::LOCAL_ACCOUNT_BOOTSTRAP_REQUIRED
                            | crate::RuntimeDiagnosticErrorClass::RECOVERYPHRASEREQUIRESCOMPLETEDUNLOCKKEY
                            | crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNAVAILABLE
                            | crate::RuntimeDiagnosticErrorClass::LOCAL_ONBOARDING_REQUIRED
                            | crate::RuntimeDiagnosticErrorClass::BINDING_STATEMENT_REQUIRED
                    )
                ) =>
            {
                return Ok(false)
            }
            Err(report) => return Err(report),
        };
        if record.facets_account_id != facets_account_id
            || record.device_id != device_id
            || record.binding_public_key_base64.as_deref() != Some(account_public_key)
        {
            return Ok(false);
        }
        match self.authority.required_account_binding() {
            Ok(binding) => Ok(binding.account_id == facets_account_id
                && binding.device_id == device_id
                && binding.account_public_key_base64.as_deref() == Some(account_public_key)),
            Err(RuntimeSyncStartError::AccountBindingRequired) => Ok(false),
            Err(error) => Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                error.diagnostic_class(),
            )),
        }
    }

    pub fn sign_cloud_session_refresh_request(
        &self,
    ) -> Result<crate::RuntimeCloudSessionRefreshProof, crate::RuntimeCloudSessionError> {
        let record = self.require_sync_link_account_record().map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                error.reason.unwrap_or(
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_LINK_RECORD_REASON_MISSING,
                ),
                false,
            );
            crate::RuntimeCloudSessionError::AccountLinkRequired
        })?;
        let account_public_key = record.binding_public_key_base64.clone().ok_or_else(|| {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_LINK_BINDING_PUBLIC_KEY_MISSING,
                false,
            );
            crate::RuntimeCloudSessionError::AccountLinkRequired
        })?;
        let signed_at_unix_ms = facets_sync::positive_unix_time_ms().ok_or_else(|| {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_REFRESH_SIGNING_TIME_UNAVAILABLE,
                false,
            );
            crate::RuntimeCloudSessionError::RefreshUnavailable
        })?;
        let request_nonce = random_url_token(32);
        let payload = CloudSessionRefreshProofPayload {
            payload_type: CLOUD_SESSION_REFRESH_PROOF_PAYLOAD_TYPE.to_string(),
            proof_version: CLOUD_SESSION_REFRESH_PROOF_VERSION,
            facets_account_id: record.facets_account_id.clone(),
            device_id: record.device_id.clone(),
            account_public_key_commitment: account_public_key_commitment(&account_public_key),
            device_public_key_commitment: device_public_key_commitment(
                &record.device_id,
                &account_public_key,
            ),
            request_nonce: request_nonce.clone(),
            signed_at_unix_ms,
        };
        let signed = match self.with_host_local_root(|local_root| {
            sign_cloud_session_refresh_proof(local_root, &payload)
        }) {
            Ok(Ok(signed)) => signed,
            Ok(Err(error)) => {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, crate::diagnostics::runtime_cloud_session_refresh_proof_signing_diagnostic_class(&error), false);
                return Err(crate::RuntimeCloudSessionError::RefreshUnavailable);
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    error.reason.diagnostic_class(),
                    false,
                );
                return Err(crate::RuntimeCloudSessionError::RefreshUnavailable);
            }
        };

        Ok(crate::RuntimeCloudSessionRefreshProof {
            proof_version: signed.proof_version,
            facets_account_id: record.facets_account_id,
            device_id: record.device_id,
            account_public_key,
            request_nonce,
            signed_payload: signed.payload_base64,
            signature: signed.signature_base64,
            signed_at_unix_ms,
        })
    }

    fn require_sync_link_account_record(
        &self,
    ) -> Result<facets_store::StoredLocalAccountBootstrapRecord, RuntimeCommandReport> {
        let record = self.require_recovery_phrase_record()?;
        if record.onboarding_completed_at_unix_ms.is_none() {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::LOCAL_ONBOARDING_REQUIRED,
            ));
        }
        if record.binding_public_key_base64.is_none()
            || record.binding_payload_base64.is_none()
            || record.binding_signature_base64.is_none()
        {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::BINDING_STATEMENT_REQUIRED,
            ));
        }
        Ok(record)
    }
}

fn trusted_sync_link_base_url(value: Option<&str>) -> Result<reqwest::Url, RuntimeCommandReport> {
    allowed_sync_link_base_url(value).ok_or_else(|| {
        RuntimeCommandReport::unavailable(
            crate::runtime_foundation::command_status::LocalRuntimeState::Error,
            crate::RuntimeDiagnosticErrorClass::SYNC_LINK_URL_UNTRUSTED,
        )
    })
}

pub(crate) fn allowed_sync_link_base_url(value: Option<&str>) -> Option<reqwest::Url> {
    let url = value
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_SYNC_LINK_BASE_URL);
    let development = cfg!(any(debug_assertions, feature = "test-support"));
    let Ok(url) = facets_sync::validate_configured_base_url(url, development) else {
        return None;
    };
    let allowed = url.path() == "/link"
        && match (url.scheme(), url.host_str()) {
            ("https", Some(host)) => sync_link_https_host_allowed(host),
            ("http", Some("127.0.0.1" | "localhost")) => url.port().is_some(),
            _ => false,
        };
    allowed.then_some(url)
}

pub use facets_runtime_foundation::runtime_foundation::sync_link_origin_policy::sync_link_https_host_allowed;

struct SyncLinkUrlParts<'a> {
    challenge_id: &'a str,
    short_code: &'a str,
    nonce: &'a str,
    facets_account_id: &'a str,
    device_id: &'a str,
    account_public_key: &'a str,
    account_public_key_commitment: &'a str,
    device_public_key_commitment: &'a str,
    callback: crate::RuntimeSyncLinkCallback,
    expires_at_unix_ms: u64,
}

fn sync_link_url(
    mut url: reqwest::Url,
    parts: &SyncLinkUrlParts<'_>,
    prefill_email: Option<&str>,
) -> String {
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("challenge", parts.challenge_id)
            .append_pair("code", parts.short_code)
            .append_pair("nonce", parts.nonce)
            .append_pair("callback", parts.callback.uri())
            .append_pair("account", parts.facets_account_id)
            .append_pair("device", parts.device_id)
            .append_pair("accountKey", parts.account_public_key)
            .append_pair("accountCommitment", parts.account_public_key_commitment)
            .append_pair("deviceCommitment", parts.device_public_key_commitment)
            .append_pair("expiresAt", &parts.expires_at_unix_ms.to_string());
        if let Some(email) = prefill_email_for_url(prefill_email) {
            query.append_pair("prefillEmail", email);
        }
    }
    url.to_string()
}

fn prefill_email_for_url(value: Option<&str>) -> Option<&str> {
    let email = value?.trim();
    if !prefill_email_plausible(email) {
        None
    } else {
        Some(email)
    }
}

fn prefill_email_plausible(email: &str) -> bool {
    if email.is_empty() || email.len() > 320 {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') || !domain.contains('.') {
        return false;
    }
    if !local.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '%' | '+' | '-')
    }) {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DecodedLinkAcknowledgement {
    link_challenge_id: String,
    facets_account_id: String,
    device_id: String,
    clerk_user_id: String,
}

fn link_countersignature_claims_match_pending_request(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    compact_jws_token: &str,
    account_subject: &str,
    pending: &facets_store::PendingLinkCountersignature,
) -> bool {
    let claims = match facets_crypto::clerk_counter_jwt_claims_from_compact_token(compact_jws_token)
    {
        Ok(claims) => claims,
        Err(error) => {
            diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::COUNTERSIGNATURE, facets_runtime_foundation::runtime_foundation::identity_verification_contracts::runtime_identity_assertion_verification_error_class(&error), false);
            return false;
        }
    };
    claims.facets_account_id == account_subject
        && claims.sub == pending.clerk_subject_id
        && claims.authority_generation == pending.authority_generation
}

fn decoded_link_acknowledgement(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    backend_acknowledgement: &str,
) -> Option<DecodedLinkAcknowledgement> {
    let payload = base64::engine::general_purpose::STANDARD
        .decode(backend_acknowledgement.trim())
        .map(Some)
        .unwrap_or_else(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_ACKNOWLEDGEMENT_BASE64,
                facets_runtime_foundation::Base64FailureSite::SecurityBase64Decode.class(&error),
                false,
            );
            None
        })?;
    serde_json::from_slice(&payload)
        .map(Some)
        .unwrap_or_else(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::SECURITY_LINK_ACKNOWLEDGEMENT_JSON,
                crate::JsonFailureSite::SecurityJson.class(error.classify()),
                false,
            );
            None
        })
}

pub(crate) fn random_url_token(len: usize) -> String {
    let mut bytes = vec![0_u8; len];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn random_short_code() -> String {
    let mut bytes = [0_u8; 5];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}
