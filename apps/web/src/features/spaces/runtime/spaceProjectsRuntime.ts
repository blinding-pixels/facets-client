import type { QuerySpacesReadModelResponseDto, ShellSpaceItem, SpaceDetailReadModelDto } from "@facets/contracts";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { type QueryClient, useMutation, useQueryClient } from "@tanstack/react-query";
import { usePlatform } from "../../../platform/context";
import { useSpaceOperationalTodayItems } from "../../shared-surfaces";
import { buildProjectHref } from "../navigation";
import type { SpaceProjectMutationViewResult, SpaceProjectsRuntimeState } from "../types";
import { listProjectsForSpace } from "./routeData";
import { spaceProjectMutationFailureMessage } from "./spaceMutationRuntime";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { awaitHostQueryReread } from "../../../platform/runtime/hostQueryReread";
import { useSpaceDetailQuery } from "./queries";
import { spacesQueryKeys } from "./queryKeys";
import { spaceRoutePresentation } from "./spaceRoutePresentation";

type SpaceProjectsRouteRuntime =
  | { status: "loading"; contextLabel: string; shellSpaces: ShellSpaceItem[]; retry: () => void }
  | {
      status: "unavailable";
      contextLabel: string;
      shellSpaces: ShellSpaceItem[];
      description: string;
      retry: () => void;
    }
  | { status: "ready"; runtime: SpaceProjectsRuntimeState; retry: () => void };

export const refreshCreatedProjectRoute = async (
  queryClient: QueryClient,
  spaceId: string,
  projectId: string,
): Promise<boolean> => {
  const queryKey = spacesQueryKeys.detail(spaceId);
  if (!await awaitHostQueryReread(queryClient, { exact: true, queryKey })) {
    return false;
  }
  const detail = queryClient.getQueryData<SpaceDetailReadModelDto>(queryKey);

  return detail !== undefined && listProjectsForSpace(detail, spaceId).some(
    (project) => project.isAccessible && project.sourceProjectId === projectId,
  );
};

export const useSpaceProjectsRuntime = ({
  navigate,
  refreshShell,
  reportStatus,
  spaceId,
  spacesSnapshot
}: {
  navigate: (href: string) => void;
  refreshShell: () => Promise<void>;
  reportStatus: (message: string) => void;
  spaceId: string;
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
}): SpaceProjectsRouteRuntime => {
  const { spacesAdapter: spacesMutationAdapter, spacesReadModelAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const mountedRef = useRef(true);
  const detailQuery = useSpaceDetailQuery(spaceId, spacesReadModelAdapter, spacesSnapshot);
  const createProjectMutation = useMutation({
    mutationFn: ({ name, pinned }: { name: string; pinned: boolean }) => spacesMutationAdapter.createProject({
      spaceId,
      name,
      clientMutationId: createClientMutationId("spaces-create-project"),
      presentation: { isPinned: pinned },
    }),
  });
  const refetchDetail = detailQuery.refetch;
  const createProjectMutate = createProjectMutation.mutateAsync;
  const data = detailQuery.data ?? null;
  const { canPublish, presentationSpaceName, presentationShellSpaces, readOnlyReason } = spaceRoutePresentation(
    spaceId,
    spacesSnapshot,
    data,
  );

  const loadRouteData = useCallback(() => {
    void Promise.allSettled([refetchDetail()]);
  }, [refetchDetail]);

  const createProject = useCallback(
    async (name: string, pinned: boolean): Promise<SpaceProjectMutationViewResult> => {
      try {
        const response = await createProjectMutate({ name, pinned });
        if (response.status === "denied" || response.status === "unavailable") {
          const message = spaceProjectMutationFailureMessage("Project creation", response);
          if (mountedRef.current) {
            reportStatus(message);
          }
          return { status: response.status, message };
        }

        if (!response.projectId) {
          const message = "Project creation applied without a host-created Project id.";
          if (mountedRef.current) {
            reportStatus(message);
          }
          return { status: "unavailable", message };
        }

        const [shellResult, routeResult] = await Promise.allSettled([
          refreshShell(),
          refreshCreatedProjectRoute(queryClient, spaceId, response.projectId),
        ]);
        const refreshed = shellResult.status === "fulfilled"
          && routeResult.status === "fulfilled"
          && routeResult.value;
        const message = refreshed
          ? `Created Project ${name}.`
          : `Created Project ${name}. It may take a moment to show up.`;
        if (!mountedRef.current) {
          return { status: response.status, message };
        }
        reportStatus(message);
        if (!refreshed) {
          return { status: "unavailable", message };
        }
        navigate(buildProjectHref(spaceId, response.projectId));
        return { status: response.status, message };
      } catch (error) {
        const message = error instanceof Error ? error.message : "Project creation is unavailable.";
        if (mountedRef.current) {
          reportStatus(message);
        }
        return { status: "unavailable", message };
      }
    },
    [createProjectMutate, navigate, queryClient, refreshShell, reportStatus, spaceId]
  );

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const todayItemsFor = useSpaceOperationalTodayItems(spaceId);
  const runtime = useMemo<SpaceProjectsRuntimeState | null>(() => {
    if (!data) {
      return null;
    }

    const projects = listProjectsForSpace(data, spaceId);

    return {
      cloudCleanupStatus: data.space.cloudCleanupStatus ?? undefined,
      contextLabel: data.space.name,
      createProject,
      canPublish,
      isReadOnly: readOnlyReason !== undefined,
      readOnlyReason,
      navigateToHref: navigate,
      projects: projects.map((project) => ({
        id: project.sourceProjectId,
        name: project.name,
        href: buildProjectHref(spaceId, project.sourceProjectId),
        today: readOnlyReason ? null : todayItemsFor(project.sourceProjectId)
      })),
      shellSpaces: presentationShellSpaces,
      spaceName: data.space.name,
      unavailableState: null
    };
  }, [canPublish, createProject, data, navigate, presentationShellSpaces, readOnlyReason, spaceId, todayItemsFor]);

  if (detailQuery.isPending && !data) {
    return {
      status: "loading",
      contextLabel: `Projects in ${presentationSpaceName}`,
      shellSpaces: presentationShellSpaces,
      retry: loadRouteData
    };
  }

  if ((detailQuery.isError && !data) || !runtime) {
    return {
      status: "unavailable",
      contextLabel: `Projects in ${presentationSpaceName}`,
      shellSpaces: presentationShellSpaces,
      description:
        detailQuery.error instanceof Error
          ? detailQuery.error.message
          : "Projects are still loading.",
      retry: loadRouteData
    };
  }

  return {
    status: "ready",
    runtime,
    retry: loadRouteData
  };
};
