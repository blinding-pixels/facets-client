use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::{
    FACETS_SPACES_APPROVE_MEMBER_RETURN, FACETS_SPACES_INVITE_MEMBER, FACETS_SPACES_REMOVE_MEMBER,
    FACETS_SPACES_UPDATE_MEMBER_ROLE,
};

#[derive(Clone)]
pub enum LocalBridgeMembershipMutation {
    Invite(facets_ipc::InviteSpaceMemberRequestDto),
    Remove(facets_ipc::RemoveSpaceMemberRequestDto),
    UpdateRole(facets_ipc::UpdateSpaceMemberRoleRequestDto),
    ApproveMemberReturn(facets_ipc::ApproveSpaceMemberReturnRequestDto),
}

impl LocalBridgeMembershipMutation {
    pub fn decode(
        command: &str,
        payload: &serde_json::Value,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> Option<Self> {
        match command {
            FACETS_SPACES_INVITE_MEMBER => decode_membership_payload(
                payload,
                diagnostics,
                facets_runtime::JsonFailureSite::BridgeMembershipInviteDecodeJson,
            )
            .map(Self::Invite),
            FACETS_SPACES_REMOVE_MEMBER => decode_membership_payload(
                payload,
                diagnostics,
                facets_runtime::JsonFailureSite::BridgeMembershipRemoveDecodeJson,
            )
            .map(Self::Remove),
            FACETS_SPACES_UPDATE_MEMBER_ROLE => decode_membership_payload(
                payload,
                diagnostics,
                facets_runtime::JsonFailureSite::BridgeMembershipUpdateRoleDecodeJson,
            )
            .map(Self::UpdateRole),
            FACETS_SPACES_APPROVE_MEMBER_RETURN => decode_membership_payload(
                payload,
                diagnostics,
                facets_runtime::JsonFailureSite::BridgeMembershipApproveReturnDecodeJson,
            )
            .map(Self::ApproveMemberReturn),
            _ => None,
        }
    }

    fn client_mutation_id(&self) -> String {
        match self {
            Self::Invite(request) => request.client_mutation_id.clone(),
            Self::Remove(request) => request.client_mutation_id.clone(),
            Self::UpdateRole(request) => request.client_mutation_id.clone(),
            Self::ApproveMemberReturn(request) => request.client_mutation_id.clone(),
        }
    }

    fn mutation_kind(&self) -> &'static str {
        match self {
            Self::Invite(_) => "spaces.invite-member",
            Self::Remove(_) => "spaces.remove-member",
            Self::UpdateRole(_) => "spaces.update-member-role",
            Self::ApproveMemberReturn(_) => "spaces.approve-member-return",
        }
    }
}

fn decode_membership_payload<T: serde::de::DeserializeOwned>(
    payload: &serde_json::Value,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    site: facets_runtime::JsonFailureSite,
) -> Option<T> {
    match serde_json::from_value(payload.clone()) {
        Ok(value) => Some(value),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "bridge-membership-decode",
                facets_runtime::RuntimeDiagnosticStage::DISPATCH_HANDLER,
                site.class(error.classify()),
                false,
            );
            None
        }
    }
}

pub enum LocalBridgeMembershipOutcome {
    Executed(facets_ipc::SpaceMembershipMutationResultDto),
    CliGrantRequired,
}

pub async fn execute_local_bridge_membership_mutation<H, A>(
    host: H,
    mutation: LocalBridgeMembershipMutation,
    authorize_live_authority: A,
) -> LocalBridgeMembershipOutcome
where
    H: facets_ipc::MembershipMutationHost,
    A: Fn(&facets_runtime::FacetsRuntime) -> Option<String> + Clone + Send + Sync + 'static,
{
    let client_mutation_id = mutation.client_mutation_id();
    let mutation_kind = mutation.mutation_kind();
    let cli_grant_required = Arc::new(AtomicBool::new(false));
    let attempt_cli_grant_required = Arc::clone(&cli_grant_required);
    let stale_client_mutation_id = client_mutation_id.clone();
    let live_authority = move |runtime: &facets_runtime::FacetsRuntime| {
        authorize_live_authority(runtime).ok_or_else(|| {
            attempt_cli_grant_required.store(true, Ordering::SeqCst);
            facets_ipc::cli_grant_stale_membership_mutation_result(
                stale_client_mutation_id.clone(),
                mutation_kind,
            )
        })
    };
    let recorded_authority = live_authority.clone();
    let response = match mutation {
        LocalBridgeMembershipMutation::Invite(request) => {
            let recorded_request = request.clone();
            facets_ipc::execute_invite_mutation(
                host,
                client_mutation_id,
                mutation_kind,
                move |runtime| facets_ipc::existing_invite_result(runtime, &recorded_request),
                move |runtime| match live_authority(runtime) {
                    Ok(authority_fingerprint) => facets_ipc::ipc_invite_space_member(
                        runtime,
                        request,
                        Some(&authority_fingerprint),
                    ),
                    Err(stale) => stale,
                },
            )
            .await
        }
        LocalBridgeMembershipMutation::Remove(request) => {
            let recorded_request = request.clone();
            facets_ipc::execute_membership_mutation(
                host,
                client_mutation_id,
                mutation_kind,
                move |runtime| match recorded_authority(runtime) {
                    Ok(authority_fingerprint) => facets_ipc::existing_remove_space_member_result(
                        runtime,
                        &recorded_request,
                        Some(&authority_fingerprint),
                    ),
                    Err(stale) => Some(stale),
                },
                move |runtime| match live_authority(runtime) {
                    Ok(authority_fingerprint) => {
                        facets_ipc::ipc_remove_space_member_for_local_bridge(
                            runtime,
                            request,
                            &authority_fingerprint,
                        )
                    }
                    Err(stale) => stale,
                },
            )
            .await
        }
        LocalBridgeMembershipMutation::UpdateRole(request) => {
            let recorded_request = request.clone();
            facets_ipc::execute_membership_mutation(
                host,
                client_mutation_id,
                mutation_kind,
                move |runtime| match recorded_authority(runtime) {
                    Ok(authority_fingerprint) => {
                        facets_ipc::existing_update_space_member_role_result(
                            runtime,
                            &recorded_request,
                            Some(&authority_fingerprint),
                        )
                    }
                    Err(stale) => Some(stale),
                },
                move |runtime| match live_authority(runtime) {
                    Ok(authority_fingerprint) => {
                        facets_ipc::ipc_update_space_member_role_for_local_bridge(
                            runtime,
                            request,
                            &authority_fingerprint,
                        )
                    }
                    Err(stale) => stale,
                },
            )
            .await
        }
        LocalBridgeMembershipMutation::ApproveMemberReturn(request) => {
            let recorded_request = request.clone();
            facets_ipc::execute_membership_mutation(
                host,
                client_mutation_id,
                mutation_kind,
                move |runtime| match recorded_authority(runtime) {
                    Ok(authority_fingerprint) => {
                        facets_ipc::existing_approve_space_member_return_result(
                            runtime,
                            &recorded_request,
                            Some(&authority_fingerprint),
                        )
                    }
                    Err(stale) => Some(stale),
                },
                move |runtime| match live_authority(runtime) {
                    Ok(authority_fingerprint) => {
                        facets_ipc::ipc_approve_space_member_return_for_local_bridge(
                            runtime,
                            request,
                            &authority_fingerprint,
                        )
                    }
                    Err(stale) => stale,
                },
            )
            .await
        }
    };
    if cli_grant_required.load(Ordering::SeqCst) {
        LocalBridgeMembershipOutcome::CliGrantRequired
    } else {
        LocalBridgeMembershipOutcome::Executed(response)
    }
}
