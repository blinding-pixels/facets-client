use super::space_deletion::{denied_delete_space, unavailable_delete_space};
use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::FORGET_SPACE_MUTATION_KIND;

use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;
use crate::{ForgetSpaceResult, SpaceProjectMutationRefusal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgetSpaceRequest {
    pub space_id: facets_sync::SpaceId,
    pub client_mutation_id: Option<String>,
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn forget_space(&self, request: ForgetSpaceRequest) -> ForgetSpaceResult {
        self.retire_local_space(
            request.space_id,
            request.client_mutation_id,
            FORGET_SPACE_MUTATION_KIND,
            |runtime, space_id| {
                let access = runtime
                    .host
                    .current_local_space_read_grant(&facets_sync::SpaceId::from(space_id))
                    .map_err(|error| {
                        unavailable_delete_space(SpaceProjectMutationRefusal::Access(error))
                    })?;
                match access.access_kind {
                    LocalSpaceReadAccessKind::ActiveMember => Err(denied_delete_space(
                        SpaceProjectMutationRefusal::ActiveMembershipForgetDenied,
                    )),
                    LocalSpaceReadAccessKind::RemovedMember
                    | LocalSpaceReadAccessKind::RevokedDevice => Ok(()),
                    LocalSpaceReadAccessKind::ClosedSpace => {
                        let status = runtime
                            .host
                            .space_cleanup_status(&facets_sync::SpaceId::from(space_id))
                            .map_err(|error| {
                                unavailable_delete_space(SpaceProjectMutationRefusal::Store(error))
                            })?;
                        if status == Some("in-progress") {
                            Err(denied_delete_space(
                                SpaceProjectMutationRefusal::SpaceCleanupInProgress,
                            ))
                        } else {
                            Ok(())
                        }
                    }
                }
            },
        )
    }
}
