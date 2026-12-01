use facets_store::{
    AccountNotificationStore, AccountSettingsStore, AddDraftStore, BackgroundAuthorityStore,
    ClerkKeyHistoryStore, CloudBackupObservationStore, DeviceSettingsStore, DocumentSearchStore,
    FileSearchStore, FilesAuthorityStore, FilesManifestStore, FilesMaterializationStore,
    FilesTreeStore, IdentityAssertionPublicationStore, InviteAdmissionStore,
    LocalAccountBootstrapStore, LocalDeviceAuthorityStore, LocalProfileAvatarStore,
    MainStoreBootstrapTransitionStore, MemberProfileStore, MembershipLifecycleEvidenceStore,
    MembershipLifecycleStore, OpaqueUpdateStore, QuickThoughtsStore, SearchIndexStore,
    ShellMutationLedgerStore, SpaceCapabilityStore, SpaceDeletionStore,
    SpaceDocumentJoinInstallStore, SpaceMembershipReconciliationStore, SpaceProjectStructureStore,
    SurfaceBindingStore, SyncAuthorityStore, SyncKeyingStateStore, SyncMlsArtifactTransportStore,
    SyncOutboxStore, SyncWorkObservationStore, TrustPinStore, TrustRecoveryNoticeStore,
    VaultAuthorityStore,
};

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub trait LocalRuntimeStoreTestSupport:
    facets_store::SpaceMembershipReconciliationTestStore + facets_store::SpaceCapabilityTestStore
{
}

#[cfg(any(test, feature = "test-support"))]
impl<T> LocalRuntimeStoreTestSupport for T where
    T: facets_store::SpaceMembershipReconciliationTestStore
        + facets_store::SpaceCapabilityTestStore
{
}

#[cfg(not(any(test, feature = "test-support")))]
#[doc(hidden)]
pub trait LocalRuntimeStoreTestSupport {}

#[cfg(not(any(test, feature = "test-support")))]
impl<T> LocalRuntimeStoreTestSupport for T {}

pub trait LocalRuntimeStore:
    OpaqueUpdateStore
    + SyncOutboxStore
    + SyncWorkObservationStore
    + SyncAuthorityStore
    + SyncMlsArtifactTransportStore
    + SpaceCapabilityStore
    + SyncKeyingStateStore
    + AccountNotificationStore
    + DocumentSearchStore
    + FileSearchStore
    + FilesManifestStore
    + FilesTreeStore
    + SearchIndexStore
    + ShellMutationLedgerStore
    + QuickThoughtsStore
    + facets_store::AccountRecordContentsStore
    + SpaceDeletionStore
    + SpaceDocumentJoinInstallStore
    + BackgroundAuthorityStore
    + VaultAuthorityStore
    + MainStoreBootstrapTransitionStore
    + InviteAdmissionStore
    + LocalDeviceAuthorityStore
    + LocalAccountBootstrapStore
    + LocalProfileAvatarStore
    + AccountSettingsStore
    + DeviceSettingsStore
    + CloudBackupObservationStore
    + AddDraftStore
    + IdentityAssertionPublicationStore
    + FilesMaterializationStore
    + FilesAuthorityStore
    + SurfaceBindingStore
    + SpaceProjectStructureStore
    + SpaceMembershipReconciliationStore
    + MembershipLifecycleStore
    + MemberProfileStore
    + TrustPinStore
    + ClerkKeyHistoryStore
    + TrustRecoveryNoticeStore
    + MembershipLifecycleEvidenceStore
    + LocalRuntimeStoreTestSupport
{
}

impl<T> LocalRuntimeStore for T where
    T: OpaqueUpdateStore
        + SyncOutboxStore
        + SyncWorkObservationStore
        + SyncAuthorityStore
        + SyncMlsArtifactTransportStore
        + SpaceCapabilityStore
        + SyncKeyingStateStore
        + AccountNotificationStore
        + DocumentSearchStore
        + FileSearchStore
        + FilesManifestStore
        + FilesTreeStore
        + SearchIndexStore
        + ShellMutationLedgerStore
        + QuickThoughtsStore
        + facets_store::AccountRecordContentsStore
        + SpaceDeletionStore
        + SpaceDocumentJoinInstallStore
        + SpaceDocumentJoinInstallStore
        + BackgroundAuthorityStore
        + VaultAuthorityStore
        + MainStoreBootstrapTransitionStore
        + InviteAdmissionStore
        + LocalDeviceAuthorityStore
        + LocalAccountBootstrapStore
        + LocalProfileAvatarStore
        + AccountSettingsStore
        + DeviceSettingsStore
        + CloudBackupObservationStore
        + AddDraftStore
        + IdentityAssertionPublicationStore
        + FilesMaterializationStore
        + FilesAuthorityStore
        + SurfaceBindingStore
        + SpaceProjectStructureStore
        + SpaceMembershipReconciliationStore
        + MembershipLifecycleStore
        + MemberProfileStore
        + TrustPinStore
        + ClerkKeyHistoryStore
        + TrustRecoveryNoticeStore
        + MembershipLifecycleEvidenceStore
        + LocalRuntimeStoreTestSupport
{
}
