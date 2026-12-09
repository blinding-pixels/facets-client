use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::AccountSealedRecordKind;
use facets_sync::relay::transport::account_sealed_record::{
    AccountSealedRecord, StoreAccountSealedRecordRequest,
};

use crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::runtime_capabilities::RuntimeAccountRecordSealing;
use crate::{RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage};

#[derive(Debug)]
pub enum AccountSealedRecordPublicationError {
    Store(crate::RuntimeStoreAccessError),
    Relay(facets_sync::RelayClientError),
    ContentsUnreadable,
    LocalRootUnavailable,
}

impl From<crate::RuntimeStoreAccessError> for AccountSealedRecordPublicationError {
    fn from(error: crate::RuntimeStoreAccessError) -> Self {
        Self::Store(error)
    }
}

impl From<facets_store::StoreError> for AccountSealedRecordPublicationError {
    fn from(error: facets_store::StoreError) -> Self {
        Self::Store(crate::RuntimeStoreAccessError::Store(error))
    }
}

impl From<facets_sync::RelayClientError> for AccountSealedRecordPublicationError {
    fn from(error: facets_sync::RelayClientError) -> Self {
        Self::Relay(error)
    }
}

pub fn account_sealed_record_error_diagnostic_class(
    error: facets_crypto::AccountSealedRecordError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_crypto::AccountSealedRecordError::TooLarge => {
            crate::RuntimeDiagnosticErrorClass::SYNC_PAYLOAD_TOO_LARGE
        }
        facets_crypto::AccountSealedRecordError::Malformed => {
            crate::RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_MALFORMED
        }
        facets_crypto::AccountSealedRecordError::OpenRefused => {
            crate::RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_OPEN_REFUSED
        }
        facets_crypto::AccountSealedRecordError::SignatureInvalid(cause) => {
            crate::SignatureVerificationFailureSite::AccountSealedRecordProfileSignatureVerification
                .class(cause)
        }
    }
}

pub trait AccountRecordContents: Sized + PartialEq + Default {
    const KIND: AccountSealedRecordKind;

    fn union(&self, other: &Self) -> Self;
    fn encode(&self) -> Result<Vec<u8>, serde_json::Error>;
    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error>;

    fn encoded_text(&self) -> Result<String, facets_store::StoreError> {
        let bytes = self
            .encode()
            .map_err(|_| facets_store::StoreError::InvalidLocalAccountState)?;
        String::from_utf8(bytes).map_err(|_| facets_store::StoreError::InvalidLocalAccountState)
    }

    fn load_held<S: facets_store::AccountRecordContentsStore + ?Sized>(
        store: &mut S,
    ) -> Result<Self, facets_store::StoreError> {
        match store.load_account_record_contents(Self::KIND)? {
            Some(held) => Self::decode(held.as_bytes())
                .map_err(|_| facets_store::StoreError::InvalidLocalAccountState),
            None => Ok(Self::default()),
        }
    }

    fn save_held<S: facets_store::AccountRecordContentsStore + ?Sized>(
        &self,
        store: &mut S,
        publication_owed: bool,
    ) -> Result<(), facets_store::StoreError> {
        store.save_account_record_contents(Self::KIND, &self.encoded_text()?, publication_owed)
    }
}

pub trait AccountRecordPublication {
    type Contents: AccountRecordContents;

    fn kind(&self) -> AccountSealedRecordKind {
        Self::Contents::KIND
    }

    fn local_contents(
        &self,
        remote: &Self::Contents,
    ) -> Result<Self::Contents, AccountSealedRecordPublicationError>;

    fn apply_merged(
        &self,
        merged: &Self::Contents,
    ) -> Result<(), AccountSealedRecordPublicationError>;

    fn stored(&self, _local: &Self::Contents) -> Result<(), AccountSealedRecordPublicationError> {
        Ok(())
    }

    fn store_even_if_unchanged(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountRecordPublished {
    Settled,
    RelayMoved,
    WaitingToHandOver,
}

pub fn account_sealed_record_publication_stage(
    kind: AccountSealedRecordKind,
) -> RuntimeDiagnosticStage {
    match kind {
        AccountSealedRecordKind::SpaceDirectory => {
            RuntimeDiagnosticStage::SPACE_DIRECTORY_PUBLICATION
        }
        AccountSealedRecordKind::QuickThoughts => {
            RuntimeDiagnosticStage::QUICK_THOUGHTS_PUBLICATION
        }
        AccountSealedRecordKind::DeviceList => RuntimeDiagnosticStage::DEVICE_LIST_PUBLICATION,
        AccountSealedRecordKind::TrustDecisions => {
            RuntimeDiagnosticStage::TRUST_DECISIONS_PUBLICATION
        }
        AccountSealedRecordKind::Invites => RuntimeDiagnosticStage::ACCOUNT_INVITES_PUBLICATION,
        AccountSealedRecordKind::Profile => RuntimeDiagnosticStage::PROFILE_PUBLICATION,
        AccountSealedRecordKind::Notices => RuntimeDiagnosticStage::NOTICES_PUBLICATION,
    }
}

pub fn record_account_record_refusal(
    diagnostics: &RuntimeDiagnosticsRecorder,
    kind: AccountSealedRecordKind,
    error_class: RuntimeDiagnosticErrorClass,
) -> AccountSealedRecordPublicationError {
    diagnostics.record_runtime_operation_error(
        RuntimeOperationErrorDiagnostic::local_for_operation(
            "product-sync",
            account_sealed_record_publication_stage(kind),
            error_class,
            true,
        ),
    );
    AccountSealedRecordPublicationError::ContentsUnreadable
}

pub(crate) struct SealedAccountRecordUpload<C> {
    pub(crate) request: StoreAccountSealedRecordRequest,
    pub(crate) local: C,
}

pub(crate) fn seal_account_record_upload<P, H>(
    publication: &P,
    host: &H,
    diagnostics: &RuntimeDiagnosticsRecorder,
    held: Option<AccountSealedRecord>,
) -> Result<Option<SealedAccountRecordUpload<P::Contents>>, AccountSealedRecordPublicationError>
where
    P: AccountRecordPublication + ?Sized,
    H: RuntimeAccountRecordSealing + ?Sized,
{
    let kind = publication.kind();
    let refused = |class| record_account_record_refusal(diagnostics, kind, class);
    let root_unavailable =
        |error: crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable| {
            refused(error.reason.diagnostic_class());
            AccountSealedRecordPublicationError::LocalRootUnavailable
        };
    let contents_unreadable = |_: serde_json::Error| {
        refused(RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_CONTENTS_UNREADABLE)
    };
    let (remote_revision, remote) = match held {
        Some(record) => {
            let sealed = STANDARD.decode(&record.sealed_record_base64).map_err(|_| {
                refused(RuntimeDiagnosticErrorClass::ACCOUNT_SEALED_RECORD_SEALED_TEXT_UNREADABLE)
            })?;
            let plaintext = host
                .open_own_account_record(kind, record.revision, &sealed)
                .map_err(root_unavailable)?
                .map_err(|error| refused(account_sealed_record_error_diagnostic_class(error)))?;
            (
                record.revision,
                P::Contents::decode(&plaintext).map_err(contents_unreadable)?,
            )
        }
        None => (0, P::Contents::default()),
    };
    let local = publication.local_contents(&remote)?;
    let merged = remote.union(&local);
    if merged != local {
        publication.apply_merged(&merged)?;
    }
    if merged == remote && !publication.store_even_if_unchanged() {
        return Ok(None);
    }
    let encoded = merged.encode().map_err(contents_unreadable)?;
    let revision = remote_revision.saturating_add(1);
    let sealed = host
        .seal_own_account_record(kind, revision, &encoded)
        .map_err(root_unavailable)?
        .map_err(|error| refused(account_sealed_record_error_diagnostic_class(error)))?;
    let request = StoreAccountSealedRecordRequest {
        client_mutation_id: host
            .own_account_record_client_mutation_id(kind, remote_revision, &encoded)
            .map_err(root_unavailable)?,
        expected_revision: remote_revision,
        revision,
        sealed_record_base64: STANDARD.encode(sealed),
        locator: host
            .own_account_record_locator(kind)
            .map_err(root_unavailable)?,
    };
    Ok(Some(SealedAccountRecordUpload { request, local }))
}

impl AccountRecordContents for facets_store::TrustDecisionsContents {
    const KIND: AccountSealedRecordKind = AccountSealedRecordKind::TrustDecisions;

    fn union(&self, other: &Self) -> Self {
        facets_store::TrustDecisionsContents::union(self, other)
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        facets_store::TrustDecisionsContents::decode(bytes)
    }
}
