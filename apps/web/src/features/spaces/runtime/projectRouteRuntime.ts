import { useLocalReminderStates } from "../../../platform/runtime";
import type { QuerySpacesReadModelResponseDto, ShellSpaceItem } from "@facets/contracts";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { usePlatform } from "../../../platform/context";
import { useWallClock } from "../../../platform/runtime";
import {
  createSharedSurfaceContext,
  projectSharedOperationalSurfaceSpace,
  useSharedSurfaceRuntime,
  useSpaceOperationalRecords,
  useSpaceOperationalSurfacesRuntime,
  type SharedSurfaceContext,
  type SharedSurfaceProjectNames,
  type SharedSurfaceSelectedItem
} from "../../shared-surfaces";
import {
  buildProjectHref,
  buildSpaceOverviewHref,
  PROJECT_ROUTE_SECTION_TARGETS,
  PROJECT_SECTION_TABS
} from "../navigation";
import type {
  ProjectHubActivityType,
  ProjectHubNotificationInput,
  ProjectRailRuntimeProject,
  ProjectRouteRuntimeInput,
  ProjectSectionId,
  ProjectRuntimeState,
  ProjectTimelineSources
} from "../types";
import { buildProjectHubState } from "./projectHubProjection";
import { buildSpaceOperationalTimelineItems } from "./spaceOperationalTimeline";
import {
  useProjectScratchPadCaptureRuntime,
  type SubmitProjectScratchPadCapture
} from "./projectScratchPadCaptureRuntime";
import { listProjectsForSpace } from "./routeData";
import { spaceProjectMutationFailureMessage } from "./spaceMutationRuntime";
import { useSpaceDetailQuery } from "./queries";
import { spaceRoutePresentation } from "./spaceRoutePresentation";
import { spaceOperationalReadNotice } from "./spaceOperationalReadNotice";

interface UseProjectRouteRuntimeOptions extends ProjectRouteRuntimeInput {
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
  activeSurface: ProjectSectionId;
  markNotificationRead: (notificationId: string) => Promise<void>;
  navigate: (href: string, options?: { replace?: boolean }) => void;
  notifications: ProjectHubNotificationInput[];
  refreshShell: () => Promise<void>;
  reportStatus: (message: string) => void;
  selectedItem?: SharedSurfaceSelectedItem | null;
  setActiveSurface: (surface: ProjectSectionId) => void;
  submitCapture: SubmitProjectScratchPadCapture;
  timelineSources?: ProjectTimelineSources;
}

type ProjectRouteRuntime =
  | { status: "loading"; contextLabel: string; shellSpaces: ShellSpaceItem[]; retry: () => void }
  | {
      status: "unavailable";
      contextLabel: string;
      shellSpaces: ShellSpaceItem[];
      description: string;
      retry: () => void;
    }
  | { status: "ready"; runtime: ProjectRuntimeState; retry: () => void };

export const useProjectRouteRuntime = ({
  activeSurface,
  markNotificationRead,
  navigate,
  notifications,
  refreshShell,
  reportStatus,
  requestedProjectId,
  selectedItem = null,
  setActiveSurface,
  submitCapture,
  spaceId,
  spacesSnapshot,
  timelineSources
}: UseProjectRouteRuntimeOptions): ProjectRouteRuntime => {
  const {
    spacesAdapter: spacesMutationAdapter,
    spacesReadModelAdapter
  } = usePlatform();
  const mountedRef = useRef(true);
  const detailQuery = useSpaceDetailQuery(spaceId, spacesReadModelAdapter, spacesSnapshot);
  const data = detailQuery.data ?? null;
  const {
    canPublish,
    presentationSpaceName,
    readOnlyReason,
    presentationShellSpaces: shellSpaces,
  } = spaceRoutePresentation(spaceId, spacesSnapshot, data);
  const [projectHubActivityFilter, setProjectHubActivityFilter] = useState<"all" | ProjectHubActivityType>("all");
  const [isReordering, setIsReordering] = useState(false);
  const [reorderStatus, setReorderStatus] = useState<string | null>(null);

  useEffect(
    () => {
      mountedRef.current = true;
      return () => {
        mountedRef.current = false;
      };
    },
    []
  );

  const snapshot = data;
  const space = snapshot?.space ?? null;
  const projects = useMemo(() => (snapshot ? listProjectsForSpace(snapshot, spaceId) : []), [snapshot, spaceId]);

  const orderedProjects = useMemo<ProjectRailRuntimeProject[]>(
    () =>
      projects.map((project) => ({
        ...project,
        href: buildProjectHref(spaceId, project.sourceProjectId)
      })),
    [projects, spaceId]
  );

  const activeProject = useMemo(() => {
    if (!snapshot) {
      return null;
    }
    if (requestedProjectId) {
      return (
        orderedProjects.find(
          (project) => project.isAccessible && project.sourceProjectId === requestedProjectId
        ) ?? null
      );
    }
    return orderedProjects.find((project) => project.isAccessible) ?? null;
  }, [orderedProjects, requestedProjectId, snapshot]);
  const requestedProjectGone = Boolean(snapshot) && !detailQuery.isFetching && Boolean(requestedProjectId) && !activeProject;
  useEffect(() => {
    if (requestedProjectGone) {
      navigate(buildSpaceOverviewHref(spaceId), { replace: true });
    }
  }, [navigate, requestedProjectGone, spaceId]);
  const operationalSurfaces = useSpaceOperationalSurfacesRuntime();
  const operationalSurface = useSpaceOperationalRecords(spaceId);
  const refetchDetail = detailQuery.refetch;
  const loadRouteData = useCallback(async () => {
    const results = await Promise.allSettled([refetchDetail()]);
    if (results.some(isFailedRouteRefreshResult)) {
      throw new Error("Project route refresh is unavailable.");
    }
  }, [refetchDetail]);
  const retryRouteData = useCallback(() => {
    void loadRouteData().catch(() => undefined);
  }, [loadRouteData]);
  const reorderProjectsMutation = useMutation({
    mutationFn: spacesMutationAdapter.reorderProjects,
  });
  const reorderProjectsMutate = reorderProjectsMutation.mutateAsync;
  const deleteProjectMutation = useMutation({
    mutationFn: spacesMutationAdapter.deleteProject,
  });

  const projectNames = useMemo<SharedSurfaceProjectNames>(
    () => Object.fromEntries(projects.map((project) => [project.sourceProjectId, project.name])),
    [projects]
  );
  const operationalReadNotice = useMemo(
    () => spaceOperationalReadNotice(operationalSurface.readState, operationalSurface.unavailableReason),
    [operationalSurface.readState, operationalSurface.unavailableReason]
  );
  const localReminderStates = useLocalReminderStates();
  const today = useWallClock();
  const projectedSurfaces = useMemo(() => {
    const operationalSpace = operationalSurface.space;
    if (!operationalSpace || !activeProject) {
      return { events: [], tasks: [], reminders: [] };
    }
    return projectSharedOperationalSurfaceSpace(operationalSpace, {
      scope: { kind: "project", sourceProjectId: activeProject.sourceProjectId },
      localReminderStates, referenceDate: today,
      labels: { spaceName: space?.name ?? null, projectNames }
    });
  }, [localReminderStates, activeProject, operationalSurface.space, projectNames, space?.name, today]);
  const sharedSurfaceContext = useMemo<SharedSurfaceContext>(() => {
    const projectName = activeProject?.name ?? "Project";

    return {
      ...createSharedSurfaceContext(
        {
          kind: "project",
          scopeId: activeProject?.sourceProjectId ?? "project-unavailable",
          heading: projectName,
          emptyStateLabel: `Nothing open in ${projectName}.`,
          selectedItem
        },
        projectedSurfaces,
        operationalReadNotice
      ),
      mutate: operationalSurfaces.mutate
    };
  }, [activeProject, operationalReadNotice, operationalSurfaces.mutate, projectedSurfaces, selectedItem]);
  const sharedSurfaceRuntime = useSharedSurfaceRuntime(sharedSurfaceContext, activeSurface === "calendar");
  const timelineItems = useMemo(
    () => buildSpaceOperationalTimelineItems(projectedSurfaces, today),
    [projectedSurfaces, today]
  );
  const activeProjectSourceId = activeProject?.sourceProjectId ?? "project-unavailable";
  const activeProjectName = activeProject?.name ?? null;
  const parentSpaceName = space?.name ?? null;
  const scratchPadCapture = useProjectScratchPadCaptureRuntime({
    activeProject,
    drafts: operationalSurfaces.draftsForSpace(spaceId),
    reportStatus,
    spaceId,
    submitCapture
  });
  const documentsTarget = useMemo(
    () => ({
      workspaceId: spaceId,
      spaceId,
      sourceProjectId: activeProjectSourceId,
      heading: `${activeProjectName ?? "Documents unavailable"} Documents`,
      projectName: activeProjectName ?? "Documents unavailable",
      parentSpaceName: parentSpaceName ?? "Space unavailable"
    }),
    [activeProjectName, activeProjectSourceId, parentSpaceName, spaceId]
  );
  const ownsSpace = space?.billingStatus.canManageBilling ?? false;
  const billingFrozen = space?.billingStatus.state === "frozen";
  const filesTarget = useMemo(
    () => ({
      scope: "project" as const,
      spaceId,
      sourceProjectId: activeProjectSourceId,
      heading: `${activeProjectName ?? "Files unavailable"} Files`,
      projectName: activeProjectName ?? "Files unavailable",
      parentSpaceName: parentSpaceName ?? "Space unavailable",
      ownsSpace,
      billingFrozen
    }),
    [activeProjectName, activeProjectSourceId, billingFrozen, ownsSpace, parentSpaceName, spaceId]
  );

  const moveProject = (direction: "left" | "right") => {
    if (!activeProject) {
      setReorderStatus("Project reordering is unavailable because no active Project is selected.");
      return;
    }
    if (isReordering) {
      return;
    }

    const activeIndex = orderedProjects.findIndex((project) => project.sourceProjectId === activeProject.sourceProjectId);
    const targetIndex = direction === "left" ? activeIndex - 1 : activeIndex + 1;
    const targetProject = orderedProjects[targetIndex];
    if (activeIndex < 0 || !targetProject) {
      setReorderStatus(`${activeProject.name} is already at the ${direction === "left" ? "start" : "end"} of the Project rail.`);
      return;
    }

    const orderedProjectIds = orderedProjects.map((project) => project.sourceProjectId);
    orderedProjectIds[activeIndex] = targetProject.sourceProjectId;
    orderedProjectIds[targetIndex] = activeProject.sourceProjectId;

    setIsReordering(true);
    setReorderStatus(`Moving ${activeProject.name} ${direction}.`);
    void reorderProjectsMutate({
        spaceId,
        orderedProjectIds
      })
      .then(async (response) => {
        if (!mountedRef.current) {
          return;
        }
        if (response.status !== "applied") {
          const message = spaceProjectMutationFailureMessage("Project reorder", response);
          setReorderStatus(`${message} ${activeProject.name} was not moved.`);
          reportStatus(message);
          return;
        }

        const [shellResult, routeResult] = await Promise.allSettled([
          refreshShell(),
          loadRouteData(),
        ]);
        if (!mountedRef.current) {
          return;
        }
        const message =
          shellResult.status === "rejected" || routeResult.status === "rejected"
            ? `${activeProject.name} moved ${direction}. It may take a moment to show up.`
            : `${activeProject.name} moved ${direction}.`;
        setReorderStatus(message);
        reportStatus(message);
      })
      .catch((error: unknown) => {
        if (!mountedRef.current) {
          return;
        }
        const message = error instanceof Error ? error.message : "Project reorder is unavailable.";
        setReorderStatus(`${message} ${activeProject.name} was not moved.`);
        reportStatus(message);
      })
      .finally(() => {
        if (mountedRef.current) {
          setIsReordering(false);
        }
      });
  };

  const deleteProject = async () => {
    if (!activeProject) {
      return;
    }
    const { name, sourceProjectId: projectId } = activeProject;
    const response = await deleteProjectMutation.mutateAsync({ spaceId, projectId }).catch(() => null);
    if (!mountedRef.current) {
      return;
    }
    if (response?.status !== "applied" && response?.status !== "replayed") {
      const message = response ? spaceProjectMutationFailureMessage("Project deletion", response) : "Project deletion didn't go through.";
      setReorderStatus(`${message} ${name} was not deleted.`);
      reportStatus(message);
      return;
    }
    reportStatus(`${name} deleted.`);
    navigate(buildSpaceOverviewHref(spaceId), { replace: true });
    void refreshShell().catch(() => undefined);
  };

  if (detailQuery.isPending && !snapshot) {
    return {
      status: "loading",
      contextLabel: `Project in ${presentationSpaceName}`,
      shellSpaces,
      retry: retryRouteData
    };
  }

  if ((detailQuery.isError && !snapshot) || !snapshot) {
    return {
      status: "unavailable",
      contextLabel: `Project in ${presentationSpaceName}`,
      shellSpaces,
      description:
        detailQuery.error instanceof Error
          ? detailQuery.error.message
          : "The requested Project is unavailable.",
      retry: retryRouteData
    };
  }

  const unavailableState = (() => {
    if (space === null) {
      return {
        heading: "Project unavailable",
        copy: "The parent Space could not be opened. Return to Home and try again.",
        returnHref: "/spaces"
      };
    }

    if (requestedProjectId && activeProject === null) {
      return {
        heading: "Project unavailable",
        copy: "The requested Project is missing or inaccessible. Return to the parent Space to recover.",
        returnHref: buildSpaceOverviewHref(spaceId)
      };
    }

    if (activeProject === null) {
      return {
        heading: "No accessible Project",
        copy: "This Space has no Projects yet.",
        returnHref: buildSpaceOverviewHref(spaceId)
      };
    }

    return null;
  })();
  const projectHref = activeProject ? buildProjectHref(spaceId, activeProject.sourceProjectId) : buildProjectHref(spaceId, activeProjectSourceId);
  const projectHubMembers = snapshot
    ? snapshot.members
        .map((member) => ({
          id: member.memberId,
          name: member.name,
          email: member.email,
          pictureDataUrl: member.pictureDataUrl,
          role: member.role,
          canRemove: member.canRemove,
          canVerify: member.canVerify,
          isRemoving: false,
          isVerificationStarting: false,
          roleChange: null
        }))
    : [];
  const hubState = buildProjectHubState({
    ...timelineSources,
    activeFilter: projectHubActivityFilter,
    members: projectHubMembers,
    notifications,
    projectHref,
    referenceDate: today,
    sourceProjectId: activeProject?.sourceProjectId ?? null,
    spaceId,
    timelineItems,
    timelineUnread: operationalReadNotice
  });
  const isReadOnly = readOnlyReason !== undefined;

  return {
    status: "ready",
    retry: retryRouteData,
    runtime: {
      activeProjectId: activeProject?.sourceProjectId ?? null,
      activeProjectName: activeProject?.name ?? null,
      activeSurface,
      documentsTarget,
      filesTarget,
      hubState,
      canPublish,
      isReadOnly,
      readOnlyReason,
      markProjectHubNotificationRead: markNotificationRead,
      navigateToHref: navigate,
      parentSpaceLabel: space?.name ?? "Space unavailable",
      projectRail: {
        activeProjectId: activeProject?.sourceProjectId ?? null,
        items: orderedProjects.map((project) => ({
          id: project.sourceProjectId,
          name: project.name,
          href: project.href,
          isPinned: project.isPinned
        })),
        instructionText:
          "Left and Right arrows move between Projects. Control with Left or Right moves the selected Project.",
        isDeleting: deleteProjectMutation.isPending,
        isReordering,
        onDeleteProject: deleteProject,
        onMoveProject: moveProject,
        onSelectProject: (projectId) => navigate(buildProjectHref(spaceId, projectId)),
        reorderStatus
      },
      setActiveSurface,
      setProjectHubActivityFilter,
      sharedSurfaceRuntime,
      shellSpaces,
      scratchPadCapture,
      spaceId,
      spaceName: space?.name ?? "Space unavailable",
      surfaceTargets: PROJECT_ROUTE_SECTION_TARGETS,
      surfaceTabs: PROJECT_SECTION_TABS,
      unavailableState
    }
  };
};

const isFailedRouteRefreshResult = (
  result: PromiseSettledResult<unknown>
): boolean => {
  if (result.status === "rejected") {
    return true;
  }

  const value = result.value;
  return (
    typeof value === "object" &&
    value !== null &&
    "isError" in value &&
    value.isError === true
  );
};
