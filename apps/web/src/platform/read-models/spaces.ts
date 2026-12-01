import { FACETS_SPACES_READ_MODEL_COMMANDS, type QuerySpaceDetailRequestDto, type SpaceDetailReadModelDto } from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";

export interface SpacesReadModelAdapter {
  detail: (request: QuerySpaceDetailRequestDto) => Promise<SpaceDetailReadModelDto>;
}

export const createSpacesReadModelAdapter = (ipc: FacetsIpcTransport): SpacesReadModelAdapter => ({
  detail: (request) => ipc.send(FACETS_SPACES_READ_MODEL_COMMANDS.detail, { request })
});
