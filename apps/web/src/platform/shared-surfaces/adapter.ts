import { FACETS_SPACE_OPERATIONAL_SURFACE_COMMANDS } from "@facets/contracts";
import type {
  ApplySpaceOperationalMutationRequestDto,
  QuerySpaceOperationalSurfacesRequestDto,
  QuerySpaceOperationalSurfacesResponseDto,
  SpaceOperationalDayRequestDto,
  SpaceOperationalDaysDto,
  SpaceOperationalSurfaceMutationResultDto
} from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";

export interface SharedSurfacesAdapter {
  loadSurfaces: (
    request: QuerySpaceOperationalSurfacesRequestDto
  ) => Promise<QuerySpaceOperationalSurfacesResponseDto>;
  applyMutation: (
    request: ApplySpaceOperationalMutationRequestDto
  ) => Promise<SpaceOperationalSurfaceMutationResultDto>;
  loadDay: (request: SpaceOperationalDayRequestDto) => Promise<SpaceOperationalDaysDto>;
}

export const createSharedSurfacesAdapter = (ipc: FacetsIpcTransport): SharedSurfacesAdapter => ({
  loadSurfaces: (request) =>
    ipc.send(FACETS_SPACE_OPERATIONAL_SURFACE_COMMANDS.loadSurfaces, { request }),
  applyMutation: (request) =>
    ipc.send(FACETS_SPACE_OPERATIONAL_SURFACE_COMMANDS.applyMutation, { request }),
  loadDay: (request) => ipc.send(FACETS_SPACE_OPERATIONAL_SURFACE_COMMANDS.loadDay, { request }),
});
