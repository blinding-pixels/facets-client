use super::{
    next_authority_for_claimed_invite, resolve_claimed_invite_trust_pin,
    validate_claimed_invite_authority_inputs_within_security_engine,
    validate_claimed_invite_processing_verifier, validate_invite_key_package_chain_against_pin,
    ClaimedInviteApprovalMetadata, ClaimedInviteGauntletAdmissionProof, LocalRuntimeStore,
    MembershipAdmissionOutcome, MembershipAdmissionProof, SecurityFailure,
    StoredInviteAuthorityRecord,
};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

pub(super) fn verify_claimed_invite_gauntlet_for_membership_admission(
    security: &super::SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    current_authority: &facets_store::SyncStreamAuthorityState,
    invite: &StoredInviteAuthorityRecord,
) -> Result<ClaimedInviteGauntletAdmissionProof, SecurityFailure> {
    validate_claimed_invite_authority_inputs_within_security_engine(current_authority, invite)?;
    validate_claimed_invite_processing_verifier(invite)?;
    let proof = resolve_claimed_invite_trust_pin(security, store, invite)?;
    validate_invite_key_package_chain_against_pin(store, invite, &proof)?;
    Ok(proof)
}

pub(super) fn admit_member_through_verified_membership_chokepoint(
    proof: MembershipAdmissionProof<'_>,
) -> Result<MembershipAdmissionOutcome, SecurityFailure> {
    match proof {
        MembershipAdmissionProof::ClaimedInvite {
            current_keying,
            current_snapshot,
            current_authority,
            invite,
            siblings,
            profile_key,
            gauntlet,
        } => {
            let key_package_bytes = match invite.key_package_bytes.as_deref() {
                Some(key_package_bytes)
                    if !gauntlet.pin_entry_id.trim().is_empty()
                        && gauntlet.pinned_authority_generation != 0
                        && !gauntlet.pinned_trust_grade.trim().is_empty() =>
                {
                    key_package_bytes
                }
                _ => {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::InviteInvalid,
                    ));
                }
            };
            let claimed_invite_approval = ClaimedInviteApprovalMetadata::from_approval(
                gauntlet.pin_entry_id.clone(),
                gauntlet.pinned_trust_grade.clone(),
                gauntlet.pinned_authority_generation,
            );
            let key_packages = std::iter::once(key_package_bytes)
                .chain(
                    siblings
                        .iter()
                        .map(|sibling| sibling.key_package_bytes.as_slice()),
                )
                .collect::<Vec<_>>();
            let add_member =
                MembershipLifecycle::admit_claimed_space_member(current_keying, &key_packages)?;
            let next_authority = next_authority_for_claimed_invite(
                current_snapshot,
                current_authority,
                invite,
                siblings,
                &gauntlet.pinned_account_binding_public_key,
                profile_key,
                add_member.epoch_advance.next_epoch().epoch,
            )?;
            Ok(MembershipAdmissionOutcome {
                epoch_transition: add_member.epoch_advance,
                next_authority,
                welcome_bytes: add_member.welcome_bytes,
                commit_bytes: add_member.commit_bytes,
                claimed_invite_approval: Some(claimed_invite_approval),
            })
        }
        MembershipAdmissionProof::MemberReturn {
            current_keying,
            current_snapshot,
            current_authority,
            request,
            gauntlet,
        } => {
            let add_member = MembershipLifecycle::admit_member_return_device(
                current_keying,
                &request.key_package_bytes,
            )?;
            let next_authority = super::member_return_admission::next_authority_for_member_return(
                current_snapshot,
                current_authority,
                request,
                &gauntlet.returning_participant_id,
                add_member.epoch_advance.next_epoch().epoch,
            )?;
            Ok(MembershipAdmissionOutcome {
                epoch_transition: add_member.epoch_advance,
                next_authority,
                welcome_bytes: add_member.welcome_bytes,
                commit_bytes: add_member.commit_bytes,
                claimed_invite_approval: None,
            })
        }
    }
}
