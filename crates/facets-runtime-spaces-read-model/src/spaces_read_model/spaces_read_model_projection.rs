use super::SpacesReadModelRuntimeHost;
use super::{
    ProjectedSpaceAuthority, QuerySpacesReadModelResponse, SpaceDetailReadModel,
    SpacesReadModelAdmissionStatus, SpacesReadModelBillingStatus, SpacesReadModelInvitePolicy,
    SpacesReadModelLifecycleStatus, SpacesReadModelMember, SpacesReadModelOpenInvite,
    SpacesReadModelProject, SpacesReadModelSpace,
};
use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;
use facets_runtime_foundation::runtime_foundation::spaces_read_model_query_vocabulary::{
    SpaceBillingManagementUnavailable, SpaceInviteDelivery,
};
use facets_store::SpaceMembershipState;

impl<H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'_, H> {
    pub fn load_spaces_read_model(
        &self,
    ) -> Result<QuerySpacesReadModelResponse, RuntimeStoreAccessError> {
        Ok(self.project(None)?.0)
    }

    pub fn load_space_detail(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceDetailReadModel, RuntimeStoreAccessError> {
        let (read_model, authority) = self.project(Some(space_id.as_str()))?;
        let (Some(space), Some(authority)) = (read_model.spaces.into_iter().next(), authority)
        else {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SpaceCapabilityRequired,
                ),
            });
        };
        let (members, open_invites) = self.roster(space_id.as_str(), &authority)?;
        Ok(SpaceDetailReadModel {
            space,
            projects: read_model.projects,
            invite_policy: read_model.invite_policies.into_iter().next(),
            members,
            open_invites,
        })
    }

    fn project(
        &self,
        requested_space_id: Option<&str>,
    ) -> Result<
        (
            QuerySpacesReadModelResponse,
            Option<ProjectedSpaceAuthority>,
        ),
        RuntimeStoreAccessError,
    > {
        self.host.ensure_local_store_open()?;
        let requested_grant = requested_space_id
            .map(|space_id| {
                read_grant_unless_joining(
                    self.host
                        .current_local_space_read_grant(&facets_sync::SpaceId::from(space_id)),
                    self.diagnostics,
                )
            })
            .transpose()?
            .flatten();
        let readable_space_ids = requested_space_id
            .is_none()
            .then(|| self.host.readable_space_ids())
            .transpose()?;
        let lock_error_state = self.authority.state();
        let (binding, current_device_binding_id) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: reason.into(),
            })?;

        let mut space_ids = Vec::new();
        if let Some(space_id) = requested_space_id {
            space_ids.push(facets_sync::SpaceId::from(space_id));
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let host_spaces = store
            .list_visible_host_space_structure_records()
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .map(|space| {
                if requested_space_id.is_none() {
                    space_ids.push(space.space_id.clone());
                }
                (space.space_id.clone(), space)
            })
            .collect::<BTreeMap<_, _>>();
        let document_installs = store
            .list_space_document_join_progress()
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        if requested_space_id.is_none() {
            space_ids.extend(
                document_installs
                    .keys()
                    .filter(|space_id| !host_spaces.contains_key(*space_id))
                    .cloned(),
            );
        }
        let mut projections = BTreeMap::new();
        let mut host_projects = BTreeMap::new();
        let mut joining_space_ids = BTreeSet::new();
        for space_id in &space_ids {
            let snapshot = store
                .load_space_capability_snapshot(&facets_sync::SpaceId::from((space_id).as_str()))
                .map_err(RuntimeStoreAccessError::from)?;
            let Some(snapshot) = snapshot else {
                if requested_space_id == Some(space_id.as_str()) {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: lock_error_state,
                        reason: crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::SpaceCapabilityRequired,
                        ),
                    });
                }
                continue;
            };
            host_projects.insert(
                space_id.clone(),
                store
                    .list_host_project_structure_records(&facets_sync::SpaceId::from(
                        (space_id).as_str(),
                    ))
                    .map_err(RuntimeStoreAccessError::from)?,
            );
            let listed_access = match self.host.local_space_read_grant_in_store(
                store.as_mut(),
                &binding,
                &current_device_binding_id,
                &facets_sync::SpaceId::from((space_id).as_str()),
                lock_error_state,
            ) {
                Ok(grant) => ListedSpaceAccess::Read(grant),
                Err(
                    error @ RuntimeStoreAccessError::SyncGateFailed {
                        reason:
                            crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceJoining, _),
                        ..
                    },
                ) if document_installs.contains_key(space_id) => {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ,
                        &error,
                    );
                    ListedSpaceAccess::Joining
                }
                Err(error) if requested_space_id == Some(space_id.as_str()) => return Err(error),
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_UNSELECTED_READ_GRANT, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, false);
                    continue;
                }
            };
            let joining = matches!(listed_access, ListedSpaceAccess::Joining);
            if joining {
                joining_space_ids.insert(space_id.clone());
            }
            let read_grant = match listed_access {
                ListedSpaceAccess::Read(grant) => Some(grant),
                ListedSpaceAccess::Joining => None,
            };
            let read_access_kind = read_grant
                .as_ref()
                .map_or(LocalSpaceReadAccessKind::ActiveMember, |grant| {
                    grant.access_kind
                });
            if !joining
                && read_access_kind == LocalSpaceReadAccessKind::ActiveMember
                && readable_space_ids
                    .as_ref()
                    .is_some_and(|readable_space_ids| !readable_space_ids.contains(space_id))
            {
                continue;
            }
            let preferred_participant_id = if requested_space_id == Some(space_id.as_str()) {
                requested_grant
                    .as_ref()
                    .map(|grant| grant.grant.participant_id.as_str())
            } else {
                read_grant
                    .as_ref()
                    .map(|grant| grant.grant.participant_id.as_str())
            };
            let Some(current_member) = snapshot.members.iter().find(|member| {
                preferred_participant_id
                    .is_none_or(|participant_id| participant_id == member.participant_id)
                    && member.account_subject == binding.account_id
                    && (!joining || member_is_visible(member, snapshot.authority.accepted_epoch))
            }) else {
                if requested_space_id == Some(space_id.as_str()) {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: lock_error_state,
                        reason: crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::SpaceCapabilityMismatch,
                        ),
                    });
                }
                continue;
            };
            let member_matches_read_access = match read_access_kind {
                LocalSpaceReadAccessKind::ActiveMember => {
                    member_is_visible(current_member, snapshot.authority.accepted_epoch)
                }
                LocalSpaceReadAccessKind::RemovedMember => true,
                LocalSpaceReadAccessKind::ClosedSpace => {
                    current_member.membership_state == SpaceMembershipState::Revoked
                }
                LocalSpaceReadAccessKind::RevokedDevice => {
                    member_is_visible(current_member, snapshot.authority.accepted_epoch)
                }
            };
            if !member_matches_read_access {
                if requested_space_id == Some(space_id.as_str()) {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: lock_error_state,
                        reason: crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::SpaceCapabilityMismatch,
                        ),
                    });
                }
                continue;
            }
            projections.insert(
                space_id.clone(),
                ProjectedSpaceAuthority {
                    closure_pending: facets_runtime_foundation::membership_policy::MembershipLifecycle::space_closure_pending_in_store(store.as_mut(), &facets_sync::SpaceId::from((space_id).as_str()))?,
                    document_install_pending: document_installs.contains_key(space_id),
                    current_participant_id: current_member.participant_id.clone(),
                    current_role: current_member.role,
                    read_access_kind,
                    snapshot,
                },
            );
        }
        let lifecycle_statuses = projections
            .keys()
            .map(|space_id| {
                lifecycle_status_for_space(
                    store.as_mut(),
                    &facets_sync::SpaceId::from((space_id).as_str()),
                )
                .map(|mut status| {
                    status.document_install = document_installs.get(space_id).copied();
                    (space_id.clone(), status)
                })
            })
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(RuntimeStoreAccessError::from)?;
        let cleanup_statuses = projections
            .keys()
            .map(|space_id| {
                let locally_owned = store
                    .load_host_space_structure_record(&facets_sync::SpaceId::from(
                        (space_id).as_str(),
                    ))?
                    .is_some_and(|space| space.owner_account_subject == binding.account_id);
                store
                    .space_cleanup_status(
                        &facets_sync::SpaceId::from((space_id).as_str()),
                        locally_owned,
                    )
                    .map(|status| (space_id.clone(), status))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let relay_freeze_reasons = projections
            .keys()
            .map(|space_id| {
                store
                    .load_space_relay_billing_status(&facets_sync::SpaceId::from(
                        (space_id).as_str(),
                    ))
                    .map(|status| {
                        (
                            space_id.clone(),
                            status.and_then(|status| status.freeze_reason),
                        )
                    })
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        drop(store);

        let mut spaces = Vec::new();
        let mut invite_policies = Vec::new();
        let mut projects = Vec::new();
        for space_id in space_ids {
            let Some(authority) = projections.get(&space_id) else {
                continue;
            };
            let joining = joining_space_ids.contains(&space_id);
            let role = space_role_label(authority.current_role).to_string();
            let host_project_rows = host_projects.remove(&space_id).unwrap_or_default();
            spaces.push(SpacesReadModelSpace {
                cloud_cleanup_status: cleanup_statuses.get(&space_id).copied().flatten(),
                space_id: space_id.clone(),
                name: host_spaces
                    .get(&space_id)
                    .map(|space| space.display_name.clone())
                    .unwrap_or_else(|| "Shared Space".to_string()),
                color_tone: host_spaces
                    .get(&space_id)
                    .map(|space| space.color_tone.clone())
                    .unwrap_or_else(|| "primary".to_string()),
                membership_role: role.clone(),
                membership_status: match authority.read_access_kind {
                    LocalSpaceReadAccessKind::ActiveMember if joining => "joining",
                    LocalSpaceReadAccessKind::ActiveMember => "active",
                    LocalSpaceReadAccessKind::RemovedMember => "removed",
                    LocalSpaceReadAccessKind::ClosedSpace => "closed",
                    LocalSpaceReadAccessKind::RevokedDevice => "device-revoked",
                }
                .to_string(),
                can_delete: !joining && holds_active_owner_authority(authority),
                can_publish: space_can_publish(joining, authority),
                billing_status: billing_status_for_authority(
                    authority,
                    relay_freeze_reasons.get(&space_id).copied().flatten(),
                ),
                lifecycle_status: lifecycle_statuses
                    .get(&space_id)
                    .cloned()
                    .unwrap_or_default(),
            });
            if joining {
                continue;
            }
            projects.extend(projects_from_host_records(
                &facets_sync::SpaceId::from(space_id.as_str()),
                host_project_rows,
            )?);
            if authority.read_access_kind == LocalSpaceReadAccessKind::ActiveMember {
                invite_policies.push(invite_policy_for_authority(
                    &facets_sync::SpaceId::from(space_id.as_str()),
                    authority,
                ));
            }
        }
        let requested_authority =
            requested_space_id.and_then(|space_id| projections.remove(space_id));
        Ok((
            QuerySpacesReadModelResponse {
                spaces,
                projects,
                invite_policies,
            },
            requested_authority,
        ))
    }

    fn roster(
        &self,
        space_id: &str,
        authority: &ProjectedSpaceAuthority,
    ) -> Result<(Vec<SpacesReadModelMember>, Vec<SpacesReadModelOpenInvite>), RuntimeStoreAccessError>
    {
        if authority.read_access_kind != LocalSpaceReadAccessKind::ActiveMember {
            return Ok((Vec::new(), Vec::new()));
        }
        let (binding, _) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: reason.into(),
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let member_presentations = visible_members_by_account(&authority.snapshot)
            .into_iter()
            .map(|member| {
                self.host
                    .read_model_member_presentation(store.as_mut(), &binding, member)
                    .map(|presentation| (member.participant_id.clone(), presentation))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(RuntimeStoreAccessError::from)?;
        drop(store);
        let mut open_invites = Vec::new();
        let requester = authority.snapshot.members.iter().find(|member| {
            member.participant_id == authority.current_participant_id
                && member_is_visible(member, authority.snapshot.authority.accepted_epoch)
        });
        let identities = self.member_identity_states(&authority.snapshot)?;
        let members = visible_members_by_account(&authority.snapshot)
            .into_iter()
            .map(|member| {
                let identity = identities
                    .get(&member.account_subject)
                    .copied()
                    .unwrap_or(MemberIdentityState::Unverified);
                let presentation = member_presentations
                    .get(&member.participant_id)
                    .cloned()
                    .unwrap_or_default();
                SpacesReadModelMember {
                    space_id: space_id.into(),
                    member_id: member.participant_id.clone(),
                    account_subject: member.account_subject.clone(),
                    is_me: requester
                        .is_some_and(|requester| requester.account_subject == member.account_subject),
                    name: presentation.display_name(),
                    picture_data_url: presentation
                        .picture_jpeg
                        .as_deref()
                        .map(|bytes| self.host.read_model_jpeg_data_url(bytes)),
                    email: presentation.email,
                    role: space_role_label(member.role).to_string(),
                    can_remove: requester.is_some_and(|requester| {
                        !authority.closure_pending
                            && facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
                                requester,
                                member,
                                authority.snapshot.authority.accepted_epoch,
                            )
                            .can_remove
                    }),
                    verified: identity == MemberIdentityState::Verified,
                    identity_unconfirmed: identity == MemberIdentityState::Unconfirmed,
                    can_verify: member.participant_id != authority.current_participant_id
                        && identity == MemberIdentityState::Unverified,
                }
            })
            .collect();
        if authority.snapshot.members.iter().any(|member| {
            member.participant_id == authority.current_participant_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
                    member,
                    member,
                    authority.snapshot.authority.accepted_epoch,
                )
                .can_manage_roster
        }) {
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
                .ok_or(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesReadModelSpacesReadModelProjectionLoadSpacesReadModelCheckClock, prior_cause: None })?;
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let settled_elsewhere =
                <facets_runtime_foundation::AccountInvitesContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?
                    .invites
                    .into_iter()
                    .filter(|entry| {
                        matches!(
                            entry.state,
                            facets_runtime_foundation::AccountInviteState::Accepted
                                | facets_runtime_foundation::AccountInviteState::Ended
                        )
                    })
                    .map(|entry| entry.invite_id)
                    .collect::<std::collections::BTreeSet<_>>();
            for invite in store
                .load_open_invite_authority_records_for_space(
                    &facets_sync::SpaceId::from(space_id.to_string().as_str()),
                    now_unix_ms,
                )?
                .into_iter()
                .filter(|invite| {
                    invite.inviter_binding.participant_id
                        == authority.current_participant_id
                        && !settled_elsewhere.contains(&invite.invite_id)
                })
            {
                let delivery = open_invite_delivery(
                    store
                        .list_invite_relay_package_uploads_for_invite(&invite.invite_id)?
                        .into_iter()
                        .find(|upload| {
                            upload.package_kind
                                == facets_store::InviteRelayPackageUploadKind::Envelope
                        })
                        .map(|upload| upload.status),
                    store.invite_first_contact_wait(&invite.invite_id)?,
                );
                open_invites.push(SpacesReadModelOpenInvite {
                    space_id: space_id.into(),
                    invite_id: invite.invite_id,
                    email: invite
                        .intended_recipient_binding
                        .claim_handle
                        .as_deref()
                        .and_then(|handle| handle.strip_prefix("email:"))
                        .map(str::to_string),
                    role: space_role_label(invite.role).to_string(),
                    expires_at_unix_ms: invite.expires_at_unix_ms,
                    delivery,
                });
            }
            let space = facets_sync::SpaceId::from(space_id.to_string().as_str());
            let held =
                <facets_runtime_foundation::AccountInvitesContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?;
            for entry in held.open_in_space(&mut **store, &space, now_unix_ms, self.host)? {
                if entry.inviter_participant_id != authority.current_participant_id
                    || store.load_invite_authority_record(&entry.invite_id)?.is_some()
                {
                    continue;
                }
                open_invites.push(SpacesReadModelOpenInvite {
                    space_id: space_id.into(),
                    invite_id: entry.invite_id.clone(),
                    email: entry
                        .recipient_claim_handle
                        .strip_prefix("email:")
                        .map(str::to_string),
                    role: space_role_label(entry.role).to_string(),
                    expires_at_unix_ms: entry.expires_at_unix_ms,
                    delivery: SpaceInviteDelivery::Sent,
                });
            }
        }
        Ok((members, open_invites))
    }
}

fn projects_from_host_records(
    space_id: &facets_sync::SpaceId,
    projects: Vec<StoredHostProjectStructureRecord>,
) -> Result<Vec<SpacesReadModelProject>, RuntimeStoreAccessError> {
    projects
        .into_iter()
        .map(|project| {
            let visible_order = usize::try_from(project.visible_order)
                .map_err(|std::num::TryFromIntError { .. }| RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesReadModelSpacesReadModelProjectionProjectsFromHostRecordsCheckProjectVisibleOrder, prior_cause: None }))?;
            Ok(SpacesReadModelProject {
                space_id: space_id.clone(),
                source_project_id: project.project_id,
                name: project.display_name,
                visible_order,
                is_pinned: project.is_pinned,
                is_accessible: project.is_accessible,
            })
        })
        .collect()
}

fn invite_policy_for_authority(
    space_id: &facets_sync::SpaceId,
    authority: &ProjectedSpaceAuthority,
) -> SpacesReadModelInvitePolicy {
    let denial_reason = invite_mutation_denial_reason(authority);
    SpacesReadModelInvitePolicy {
        space_id: space_id.clone(),
        can_invite: denial_reason.is_none(),
        default_role: "member".to_string(),
        available_roles: vec![
            "admin".to_string(),
            "member".to_string(),
            "viewer".to_string(),
        ],
        unavailable_reason: denial_reason,
        helper_text: invite_policy_helper_text(authority),
    }
}

pub(super) fn space_role_label(role: SpaceRole) -> &'static str {
    match role {
        SpaceRole::Owner => "owner",
        SpaceRole::Admin => "admin",
        SpaceRole::Member => "member",
        SpaceRole::Viewer => "viewer",
    }
}

fn space_can_publish(joining: bool, authority: &ProjectedSpaceAuthority) -> bool {
    !joining
        && authority.read_access_kind == LocalSpaceReadAccessKind::ActiveMember
        && authority.current_role.may_publish()
}

fn holds_active_owner_authority(authority: &ProjectedSpaceAuthority) -> bool {
    authority.read_access_kind == LocalSpaceReadAccessKind::ActiveMember
        && authority.current_role == SpaceRole::Owner
}

fn billing_status_for_authority(
    authority: &ProjectedSpaceAuthority,
    relay_freeze_reason: Option<facets_sync::RelayFreezeReason>,
) -> SpacesReadModelBillingStatus {
    let can_manage_billing = holds_active_owner_authority(authority);
    SpacesReadModelBillingStatus {
        state: if relay_freeze_reason.is_some() {
            "frozen"
        } else {
            "active"
        }
        .to_string(),
        freeze_reason: relay_freeze_reason.map(|reason| reason.as_str().to_string()),
        can_manage_billing,
        management_unavailable_reason: (!can_manage_billing)
            .then_some(SpaceBillingManagementUnavailable::OwnerAuthorityRequired),
    }
}

fn lifecycle_status_for_space(
    store: &mut dyn LocalRuntimeStore,
    space_id: &facets_sync::SpaceId,
) -> Result<SpacesReadModelLifecycleStatus, StoreError> {
    Ok(SpacesReadModelLifecycleStatus {
        admission: admission_status_for_space(store, space_id)?,
        document_install: None,
    })
}

fn admission_status_for_space(
    store: &mut dyn LocalRuntimeStore,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<SpacesReadModelAdmissionStatus>, StoreError> {
    let durable_status = store
        .list_space_membership_reconciliation_jobs(space_id)?
        .into_iter()
        .filter(|job| job.status == SpaceMembershipReconciliationStatus::FailedRetryable)
        .filter_map(|job| {
            let reason = crate::InviteAdmissionRefusal::stored_space_plan_admission_block(
                job.last_error_class.as_deref()?,
            )?;
            Some(SpacesReadModelAdmissionStatus {
                state: "blocked".to_string(),
                reason: reason.as_str().to_string(),
                updated_at_unix_ms: job.updated_at_unix_ms,
            })
        })
        .max_by_key(|status| status.updated_at_unix_ms);
    let invite_status = store
        .load_invite_admission_seat_waits(space_id)?
        .into_iter()
        .filter_map(|(seat_wait, updated_at_unix_ms)| {
            let reason =
                crate::InviteAdmissionRefusal::stored_space_plan_admission_block(&seat_wait)?;
            Some(SpacesReadModelAdmissionStatus {
                state: "blocked".to_string(),
                reason: reason.as_str().to_string(),
                updated_at_unix_ms,
            })
        })
        .max_by_key(|status| status.updated_at_unix_ms);
    Ok([durable_status, invite_status]
        .into_iter()
        .flatten()
        .max_by_key(|status| status.updated_at_unix_ms))
}

pub(super) fn recipient_has_verified_inviter_pin(
    store: &mut dyn LocalRuntimeStore,
    recipient_account_subject: &str,
    inviter_account_subject: &str,
) -> Result<bool, StoreError> {
    match store.ensure_trust_dependent_operations_allowed(
        recipient_account_subject,
        inviter_account_subject,
    ) {
        Ok(()) => {}
        Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => return Ok(false),
        Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => {
            return Err(error);
        }
    }
    Ok(store
        .load_active_trust_pin(recipient_account_subject, inviter_account_subject)?
        .is_some())
}

pub(super) fn resolve_current_member<'a>(
    snapshot: &'a StoredSpaceCapabilitySnapshot,
    account_subject: &str,
    preferred_participant_id: Option<&str>,
) -> Option<&'a StoredSpaceMemberAuthorityRecord> {
    let accepted_epoch = snapshot.authority.accepted_epoch;
    if let Some(participant_id) = preferred_participant_id {
        return snapshot
            .members
            .iter()
            .find(|member| member.participant_id == participant_id)
            .filter(|member| member.account_subject == account_subject)
            .filter(|member| member_is_visible(member, accepted_epoch));
    }

    snapshot.members.iter().find(|member| {
        member.account_subject == account_subject && member_is_visible(member, accepted_epoch)
    })
}

fn visible_members_by_account(
    snapshot: &StoredSpaceCapabilitySnapshot,
) -> Vec<&StoredSpaceMemberAuthorityRecord> {
    let mut preferred_by_account = BTreeMap::new();
    for member in snapshot
        .members
        .iter()
        .filter(|member| member_is_visible(member, snapshot.authority.accepted_epoch))
    {
        preferred_by_account
            .entry(member.account_subject.as_str())
            .and_modify(|preferred: &mut &StoredSpaceMemberAuthorityRecord| {
                if (member.granted_at_epoch, member.participant_id.as_str())
                    > (
                        preferred.granted_at_epoch,
                        preferred.participant_id.as_str(),
                    )
                {
                    *preferred = member;
                }
            })
            .or_insert(member);
    }

    snapshot
        .members
        .iter()
        .filter(|member| member_is_visible(member, snapshot.authority.accepted_epoch))
        .filter(|member| {
            preferred_by_account
                .get(member.account_subject.as_str())
                .is_some_and(|preferred| preferred.participant_id == member.participant_id)
        })
        .collect()
}

pub fn member_is_visible(member: &StoredSpaceMemberAuthorityRecord, accepted_epoch: u64) -> bool {
    facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
        member,
        member,
        accepted_epoch,
    )
    .can_read
}

fn read_grant_unless_joining<G>(
    grant: Result<G, RuntimeStoreAccessError>,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Option<G>, RuntimeStoreAccessError> {
    match grant {
        Ok(grant) => Ok(Some(grant)),
        Err(
            error @ RuntimeStoreAccessError::SyncGateFailed {
                reason: crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceJoining, _),
                ..
            },
        ) => {
            diagnostics.record_store_access_error_causes(
                crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ,
                &error,
            );
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn open_invite_delivery(
    envelope_upload: Option<facets_store::InviteRelayPackageUploadStatus>,
    first_contact_wait: Option<facets_store::InviteFirstContactWait>,
) -> SpaceInviteDelivery {
    use facets_store::InviteRelayPackageUploadStatus as Status;
    match envelope_upload {
        None => match first_contact_wait {
            Some(facets_store::InviteFirstContactWait::Seat(seat_wait)) => {
                match crate::InviteAdmissionRefusal::stored_space_plan_admission_block(&seat_wait) {
                    Some(crate::InviteAdmissionRefusal::Relay(
                        facets_sync::RelayErrorClass::MemberLimitExceeded
                        | facets_sync::RelayErrorClass::SeatOverage,
                    )) => SpaceInviteDelivery::SpaceFull,
                    _ => SpaceInviteDelivery::BillingBlocked,
                }
            }
            Some(facets_store::InviteFirstContactWait::Deferred) => {
                SpaceInviteDelivery::WaitingForConnection
            }
            None => SpaceInviteDelivery::Sending,
        },
        Some(Status::Accepted | Status::AwaitingRecipient) => SpaceInviteDelivery::Sent,
        Some(
            Status::Pending | Status::Publishing | Status::FailedRetryable | Status::FailedTerminal,
        ) => SpaceInviteDelivery::Sending,
    }
}

pub(super) fn invite_mutation_denial_reason(
    authority: &ProjectedSpaceAuthority,
) -> Option<crate::SyncGateRefusal> {
    if authority.closure_pending {
        return Some(crate::SyncGateRefusal::Store(
            facets_store::SyncGateReason::SpaceClosing,
            facets_store::StoreSyncGateCause::Direct,
        ));
    }
    if authority.document_install_pending {
        return Some(crate::SyncGateRefusal::Store(
            facets_store::SyncGateReason::SpaceJoining,
            facets_store::StoreSyncGateCause::Direct,
        ));
    }
    let requester_can_invite = authority
        .snapshot
        .members
        .iter()
        .find(|member| member.participant_id == authority.current_participant_id)
        .is_some_and(|requester| {
            facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
                requester,
                requester,
                authority.snapshot.authority.accepted_epoch,
            )
            .can_invite
        });
    if !requester_can_invite {
        return Some(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::OwnerAuthorityRequired,
        ));
    }

    None
}

fn invite_policy_helper_text(authority: &ProjectedSpaceAuthority) -> String {
    match invite_mutation_denial_reason(authority) {
        Some(crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceClosing, ..)) => "This Space is closing. Existing content remains readable; changes are paused.".to_string(),
        Some(crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceJoining, ..)) => "You can invite people once this Space's documents have arrived on this device.".to_string(),
        Some(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::OwnerAuthorityRequired,
        )) => "Only Space owners and admins can issue invites.".to_string(),
        Some(_) | None => {
            "Invite collaborators by verified email. When they join, a paid Space seat is added to the owner's billing."
                .to_string()
        }
    }
}

use crate::{LocalRuntimeStore, RuntimeSpacesReadModel, RuntimeStoreAccessError};
use facets_store::{
    SpaceMembershipReconciliationStatus, SpaceRole, StoreError, StoredHostProjectStructureRecord,
    StoredSpaceCapabilitySnapshot, StoredSpaceMemberAuthorityRecord,
};
use std::collections::{BTreeMap, BTreeSet};

enum ListedSpaceAccess {
    Read(crate::runtime_foundation::space_grant_contracts::LocalSpaceReadGrant),
    Joining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberIdentityState {
    Unverified,
    Verified,
    Unconfirmed,
}

impl<H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'_, H> {
    fn member_identity_states(
        &self,
        snapshot: &facets_store::StoredSpaceCapabilitySnapshot,
    ) -> Result<std::collections::BTreeMap<String, MemberIdentityState>, RuntimeStoreAccessError>
    {
        let mut states = std::collections::BTreeMap::new();
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(states);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        for member in &snapshot.members {
            if member.account_subject == binding.account_id {
                continue;
            }
            let state = match store.ensure_trust_dependent_operations_allowed(
                &binding.account_id,
                &member.account_subject,
            ) {
                Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
                    MemberIdentityState::Unconfirmed
                }
                Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => {
                    return Err(error.into());
                }
                Ok(()) => match store
                    .load_active_trust_pin(&binding.account_id, &member.account_subject)?
                {
                    Some(pin)
                        if pin.trust_source == facets_store::TrustPinSource::ManuallyVerified =>
                    {
                        MemberIdentityState::Verified
                    }
                    _ => MemberIdentityState::Unverified,
                },
            };
            states.insert(member.account_subject.clone(), state);
        }
        Ok(states)
    }
}
