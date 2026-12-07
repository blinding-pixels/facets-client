import type {
  CaptureAssigneeMemberDto,
  QuerySpacesReadModelResponseDto,
  SpaceDetailReadModelDto,
} from "@facets/contracts";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { usePlatform } from "../../../platform/context";
import type { SpacesReadModelAdapter } from "../../../platform/read-models";
import { spacesQueryKeys } from "./queryKeys";
import { findSpace, listProjectsForSpace } from "./routeData";

export const useSpaceDetailQuery = (
  spaceId: string,
  adapter: SpacesReadModelAdapter,
  catalogSnapshot: QuerySpacesReadModelResponseDto | null,
) => {
  const query = useQuery({
    queryFn: () => adapter.detail({ spaceId }),
    queryKey: spacesQueryKeys.detail(spaceId),
  });
  const closedDetail = useMemo((): SpaceDetailReadModelDto | undefined => {
    const closed = catalogSnapshot ? findSpace(catalogSnapshot, spaceId) : null;
    return catalogSnapshot && closed?.membershipStatus === "closed"
      ? {
          space: closed,
          projects: listProjectsForSpace(catalogSnapshot, spaceId),
          invitePolicy: null,
          members: [],
          openInvites: [],
        }
      : undefined;
  }, [catalogSnapshot, spaceId]);
  return { ...query, data: query.data ?? closedDetail };
};

export const useSpaceMembers = (spaceId: string): CaptureAssigneeMemberDto[] => {
  const { spacesReadModelAdapter } = usePlatform();
  const members = useSpaceDetailQuery(spaceId, spacesReadModelAdapter, null).data?.members;
  return useMemo(() => (members ?? []).map(({ memberId, name }) => ({ memberId, name })), [members]);
};
