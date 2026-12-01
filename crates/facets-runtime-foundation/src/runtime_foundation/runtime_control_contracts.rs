use facets_store::{NewSyncAuthorityState, StoreError};
use facets_sync::{ReplayAppendOutcome, ReplayControlEnvelope};
use serde::{Deserialize, Serialize};
use std::fmt;

pub enum SyncAuthorityPersistenceAuthorization<'a> {
    RuntimeAuthoredTransition,
    RemoteControlReplay {
        control: &'a ReplayControlEnvelope,
        admission_source: Option<RuntimeControlAdmissionSourceKind>,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeControlEnvelopePayload {
    pub next_authority: NewSyncAuthorityState,
    pub admission_source: Option<RuntimeControlAdmissionSource>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeControlAdmissionSource {
    pub source_kind: RuntimeControlAdmissionSourceKind,
    pub source_record_id: String,
    #[serde(default)]
    pub pre_admitted_until_unix_ms: Option<u64>,
    #[serde(default)]
    pub pre_admitted_invited_email: Option<String>,
    pub frozen_native_relay_sequence: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeControlAdmissionSourceKind {
    InviteClaim,
    DeviceAdmissionApproval,
}

impl fmt::Debug for RuntimeControlEnvelopePayload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeControlEnvelopePayload")
            .field("next_authority", &self.next_authority)
            .field("admission_source", &self.admission_source)
            .finish()
    }
}

impl fmt::Debug for RuntimeControlAdmissionSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeControlAdmissionSource")
            .field("source_kind", &self.source_kind)
            .field("source_record_id", &self.source_record_id)
            .field(
                "pre_admitted_until_unix_ms",
                &self.pre_admitted_until_unix_ms,
            )
            .field(
                "pre_admitted_invited_email",
                &self
                    .pre_admitted_invited_email
                    .as_ref()
                    .map(|_| "<redacted>"),
            )
            .finish()
    }
}

impl fmt::Debug for RuntimeControlAdmissionSourceKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InviteClaim => "InviteClaim",
            Self::DeviceAdmissionApproval => "DeviceAdmissionApproval",
        })
    }
}

impl RuntimeControlEnvelopePayload {
    pub fn encode(
        next_authority: NewSyncAuthorityState,
        admission_source: Option<RuntimeControlAdmissionSource>,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<Vec<u8>, StoreError> {
        serde_json::to_vec(&Self {
            next_authority,
            admission_source,
        })
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                context,
                crate::JsonFailureSite::SyncCauseJson.class(error.classify()),
                false,
            );
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
        })
    }

    pub fn decode(
        bytes: &[u8],
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<Self, StoreError> {
        serde_json::from_slice(bytes).map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                context,
                crate::JsonFailureSite::SyncCauseJson.class(error.classify()),
                false,
            );
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
        })
    }

    pub fn validate_envelope_binding(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<(), StoreError> {
        if self.next_authority.authority.scope_id != *scope_id
            || self.next_authority.authority.stream_id != stream_id
            || self.next_authority.authority.accepted_epoch != epoch
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        Ok(())
    }

    pub fn into_next_authority(
        self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<NewSyncAuthorityState, StoreError> {
        self.validate_envelope_binding(scope_id, stream_id, epoch)?;
        Ok(self.next_authority)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceivedControlEnvelopeStep {
    Settled(ReplayAppendOutcome),
    HeldForInheritedParticipantAssertion,
}

pub fn replay_control_authority_check_envelope(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    control: &ReplayControlEnvelope,
) -> Result<SyncEnvelope, StoreError> {
    Ok(SyncEnvelope {
        scope_id: control.scope_id.clone(),
        stream_id: control.stream_id.clone(),
        epoch: control.epoch,
        lane_sequence: control.sequence,
        kind: EnvelopeKind::Control,
        protected_body: control.protected_body.clone(),
        relay_signed_header_json: serde_json::to_string(&control.authority).map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SECURITY_CONTROL_AUTHORITY_HEADER_ENCODE,
                crate::JsonFailureSite::SyncCauseJson.class(
                    error.classify(),
                ),
                false,
            );
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_REPLAY_CONTROL_JSON_ENCODE,
                crate::JsonFailureSite::SyncCauseJson.class(
                    error.classify(),
                ),
                false,
            );
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
        })?,
    })
}

pub fn replay_control_from_openmls_envelope(
    envelope: &SyncEnvelope,
    public_data: &facets_sync::RelaySignedHeader,
    relay_sequence: u64,
    payload_bytes: Vec<u8>,
) -> ReplayControlEnvelope {
    ReplayControlEnvelope {
        scope_id: envelope.scope_id.clone(),
        stream_id: envelope.stream_id.clone(),
        epoch: envelope.epoch,
        sequence: envelope.lane_sequence,
        remote_sequence: relay_sequence,
        authority: public_data.clone(),
        protected_body: envelope.protected_body.clone(),
        payload_bytes,
    }
}

use facets_crypto::EnvelopeKind;
use facets_sync::SyncEnvelope;

pub trait RuntimeControlHost {
    fn sync_authority_from_new(
        &self,
        authority: &facets_store::NewSyncAuthorityState,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;

    fn verify_bootstrapped_participants_against_published_assertions(
        &self,
        bootstrapped_authority: &facets_store::SyncStreamAuthorityState,
    ) -> Result<crate::AdmittedParticipantIdentityVerdict, facets_store::StoreError>;
    fn refuse_joiner_control_admission(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> facets_sync::ReplayAppendOutcome;
    fn apply_joiner_bootstrap_control_envelope(
        &self,
        store: crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        payload: crate::RuntimeControlEnvelopePayload,
        received_application: facets_store::ReceivedMlsApplicationState,
        sender_mls_signature_key: &[u8],
        sender_credential_bytes: &[u8],
        head_attestation: Option<&facets_crypto::EnvelopeHeadAttestation>,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>;
}
