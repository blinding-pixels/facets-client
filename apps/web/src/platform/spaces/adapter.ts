import {
  FACETS_SPACES_COMMANDS,
  FACETS_SPACES_READ_MODEL_COMMANDS,
  type AcceptSpaceInviteRequestDto,
  type AcceptSpaceInviteResponseDto,
  type CancelSpaceInviteRequestDto,
  type CreateProjectRequestDto,
  type CreateProjectResponseDto,
  type CreateSpaceRequestDto,
  type CreateSpaceResponseDto,
  type DeleteProjectRequestDto,
  type DeleteSpaceRequestDto,
  type ForgetSpaceRequestDto,
  type InviteSpaceMemberRequestDto,
  type OpenSpaceBillingRequestDto,
  type OpenSpaceBillingResponseDto,
  type OpenSpaceRequestDto,
  type QueryOwnMemberReturnRequestsRequestDto,
  type QueryOwnMemberReturnRequestsResponseDto,
  type QueryPendingSpaceInvitesRequestDto,
  type QueryPendingSpaceInvitesResponseDto,
  type QuerySpaceStorageRequestDto,
  type QuerySpaceStorageResponseDto,
  type RemoveSpaceMemberRequestDto,
  type RetryMembershipActionRequestDto,
  type UpdateSpaceMemberRoleRequestDto,
  type ReorderSpaceProjectsRequestDto,
  type SpaceProjectMutationResponseDto,
  type SpaceMembershipMutationResultDto
} from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";
import type { BackendCommandDto } from "../runtime";

export interface SpacesAdapter {
  acceptInvite: (request: AcceptSpaceInviteRequestDto) => Promise<AcceptSpaceInviteResponseDto>;
  queryPendingInvites: (request: QueryPendingSpaceInvitesRequestDto) => Promise<QueryPendingSpaceInvitesResponseDto>;
  queryOwnMemberReturns: (request: QueryOwnMemberReturnRequestsRequestDto) => Promise<QueryOwnMemberReturnRequestsResponseDto>;
  createSpace: (request: CreateSpaceRequestDto) => Promise<CreateSpaceResponseDto>;
  createProject: (request: CreateProjectRequestDto) => Promise<CreateProjectResponseDto>;
  reorderProjects: (request: ReorderSpaceProjectsRequestDto) => Promise<SpaceProjectMutationResponseDto>;
  deleteProject: (request: DeleteProjectRequestDto) => Promise<SpaceProjectMutationResponseDto>;
  deleteSpace: (request: DeleteSpaceRequestDto) => Promise<SpaceMembershipMutationResultDto>;
  forgetSpace: (request: ForgetSpaceRequestDto) => Promise<SpaceProjectMutationResponseDto>;
  openSpace: (request: OpenSpaceRequestDto) => Promise<BackendCommandDto>;
  openPaidBilling: (request: OpenSpaceBillingRequestDto) => Promise<OpenSpaceBillingResponseDto>;
  queryStorage: (request: QuerySpaceStorageRequestDto) => Promise<QuerySpaceStorageResponseDto>;
  inviteMember: (request: InviteSpaceMemberRequestDto) => Promise<SpaceMembershipMutationResultDto>;
  removeMember: (request: RemoveSpaceMemberRequestDto) => Promise<SpaceMembershipMutationResultDto>;
  cancelInvite: (request: CancelSpaceInviteRequestDto) => Promise<SpaceMembershipMutationResultDto>;
  retryMembershipAction: (request: RetryMembershipActionRequestDto) => Promise<SpaceMembershipMutationResultDto>;
  updateMemberRole: (request: UpdateSpaceMemberRoleRequestDto) => Promise<SpaceMembershipMutationResultDto>;
}

export const createSpacesAdapter = (ipc: FacetsIpcTransport): SpacesAdapter => ({
  acceptInvite: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.acceptInvite, { request }),
  queryPendingInvites: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.pendingInvitesQuery, { request }),
  queryOwnMemberReturns: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.ownMemberReturnsQuery, { request }),
  createSpace: (request) => ipc.send(FACETS_SPACES_COMMANDS.createSpace, { request }),
  createProject: (request) => ipc.send(FACETS_SPACES_COMMANDS.createProject, { request }),
  reorderProjects: (request) => ipc.send(FACETS_SPACES_COMMANDS.reorderProjects, { request }),
  deleteProject: (request) => ipc.send(FACETS_SPACES_COMMANDS.deleteProject, { request }),
  deleteSpace: (request) => ipc.send(FACETS_SPACES_COMMANDS.deleteSpace, { request }),
  forgetSpace: (request) => ipc.send(FACETS_SPACES_COMMANDS.forgetSpace, { request }),
  openSpace: (request) => ipc.send(FACETS_SPACES_COMMANDS.openSpace, { request }),
  openPaidBilling: (request) => ipc.send(FACETS_SPACES_COMMANDS.openPaidBilling, { request }),
  queryStorage: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.storageQuery, { request }),
  inviteMember: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.inviteMember, { request }),
  removeMember: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.removeMember, { request }),
  cancelInvite: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.cancelInvite, { request }),
  retryMembershipAction: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.retryMembershipAction, { request }),
  updateMemberRole: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.updateMemberRole, { request })
});
