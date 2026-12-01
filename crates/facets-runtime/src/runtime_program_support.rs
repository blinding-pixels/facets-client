use crate::FacetsRuntime;
use facets_runtime_foundation::bootstrap::main_store_access::{
    MainStoreAccessError, MainStoreGuard,
};

pub use facets_store::{BackgroundNotificationState, BackgroundOccurrenceFaultFixture};

#[cfg(feature = "test-support")]
impl FacetsRuntime {
    pub fn test_fixture_with_sqlcipher_inspection_config<T>(
        &self,
        db_path: std::path::PathBuf,
        inspect: impl FnOnce(facets_store::SqlcipherStoreConfig) -> T,
    ) -> T {
        let key = self
            .account()
            .with_host_local_root(facets_crypto::derive_sqlcipher_database_key)
            .expect("fixture account must be unlocked");
        inspect(
            facets_store::SqlcipherStoreConfig::new(db_path, key).without_process_lock_for_tests(),
        )
    }

    pub fn test_support_store_lock(&self) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        self.store.main_store_handle_lock()
    }
}

#[cfg(feature = "test-support")]
impl FacetsRuntime {
    pub fn test_support_seed_recipient_awaiting_document_baseline(
        &self,
        space_id: &facets_sync::SpaceId,
    ) {
        let native_stream_id = facets_sync::SPACE_AUTHORITY_STREAM_ID.to_string();
        let grant = self
            .test_support_persisted_active_space_grant_for_stream(space_id, &native_stream_id)
            .expect("structure grant lookup should succeed")
            .expect("structure grant should exist");
        let mut store = self
            .test_support_store_lock()
            .expect("store lock should succeed");
        let authority = store
            .load_sync_authority_state(&grant.scope_id, &native_stream_id)
            .expect("structure authority lookup should succeed")
            .expect("structure authority should exist")
            .authority;
        let minted_account_subject = authority
            .participants
            .iter()
            .find(|participant| participant.participant_id == grant.participant_id)
            .expect("local participant should be present in structure authority")
            .account_subject
            .clone();
        let admission_author = authority
            .devices
            .iter()
            .find(|device| device.device_id == grant.device_id.as_str())
            .expect("admission author device should be present in structure authority");
        let existing = store
            .load_authority_grant_provenance_records(space_id)
            .expect("admission provenance lookup should succeed")
            .into_iter()
            .filter(|provenance| {
                provenance.accepted_epoch == grant.accepted_epoch
                    && provenance.minted_participant_id.as_deref()
                        == Some(grant.participant_id.as_str())
                    && provenance.minted_device_id.as_deref() == Some(grant.device_id.as_str())
            })
            .collect::<Vec<_>>();
        if existing.is_empty() {
            store
                .save_authority_grant_provenance_record(
                    facets_store::NewAuthorityGrantProvenanceRecord {
                        source_kind:
                            facets_store::AuthorityGrantSourceKind::DeviceAdmissionApproval,
                        source_record_id: format!(
                            "test-document-baseline-admission:{space_id}:{}:{}",
                            grant.accepted_epoch, grant.device_id
                        ),
                        source_authority_event_id: authority.authority_frontier_id.clone(),
                        claim_authority_event_id: None,
                        space_id: space_id.clone(),
                        minted_account_subject,
                        minted_participant_id: Some(grant.participant_id.clone()),
                        minted_device_id: Some(grant.device_id.clone()),
                        authorized_by_participant_id: admission_author.participant_id.clone(),
                        authorized_by_device_id: admission_author.device_id.clone(),
                        accepted_epoch: grant.accepted_epoch,
                        trust_pin_entry_id: None,
                        trust_grade_at_approval: None,
                        authority_generation_at_approval: None,
                        authority_frontier_id: Some(authority.authority_frontier_id),
                        device_sequence_frontier: None,
                    },
                )
                .expect("test admission provenance should seed");
        } else {
            assert!(
                existing.iter().all(|provenance| {
                    provenance.authorized_by_participant_id == admission_author.participant_id
                        && provenance.authorized_by_device_id == admission_author.device_id
                }),
                "existing admission provenance must name the requested author"
            );
        }
        let publisher_binding = store
            .load_document_baseline_epoch_author_binding(&grant.scope_id, &native_stream_id)
            .expect("test document baseline publisher binding should load");
        if let Some(publisher_binding) = publisher_binding {
            assert_eq!(publisher_binding.epoch, grant.accepted_epoch);
            assert_eq!(
                publisher_binding.participant_id,
                admission_author.participant_id
            );
            assert_eq!(publisher_binding.device_id, admission_author.device_id);
        } else {
            store
                .seed_document_baseline_epoch_author_binding_for_test(
                    &grant.scope_id,
                    &native_stream_id,
                    facets_store::DocumentBaselineEpochAuthorBinding {
                        epoch: grant.accepted_epoch,
                        participant_id: admission_author.participant_id.clone(),
                        device_id: admission_author.device_id.clone(),
                        source: facets_store::DocumentBaselineEpochAuthorSource::DeviceAdmission,
                    },
                )
                .expect("test document baseline publisher binding should seed");
        }
        store
            .record_membership_lifecycle_evidence(facets_store::NewMembershipLifecycleEvidence {
                space_id: space_id.clone(),
                participant_id: grant.participant_id.clone(),
                admitted_at_epoch: grant.accepted_epoch,
                observer_role: facets_store::MembershipLifecycleObserverRole::Recipient,
                completed_milestones: facets_store::MembershipLifecycleMilestones::one(
                    facets_store::MembershipLifecycleMilestone::InviteClaimed,
                ),
            })
            .expect("recipient bootstrap evidence should seed");
    }
}
