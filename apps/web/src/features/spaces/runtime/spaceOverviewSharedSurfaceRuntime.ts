import { useLocalReminderStates } from "../../../platform/runtime";
import { useMemo } from "react";
import {
  createSharedSurfaceContext,
  projectSharedOperationalSurfaceSpace,
  useSharedSurfaceRuntime,
  useSpaceOperationalRecords,
  useSpaceOperationalSurfacesRuntime,
  type SharedSurfaceCapturePreview,
  type SharedSurfaceContext,
  type SharedSurfaceProjectNames,
  type SharedSurfaceSelectedItem,
  type SharedSurfaceTargetOption
} from "../../shared-surfaces";
import { useWallClock } from "../../../platform/runtime";
import { spaceOperationalReadNotice } from "./spaceOperationalReadNotice";

interface SpaceOverviewSharedSurfaceProject {
  sourceProjectId: string;
  name: string;
  isAccessible: boolean;
}

interface UseSpaceOverviewSharedSurfaceRuntimeOptions {
  calendarShown: boolean;
  previewCapture?: SharedSurfaceCapturePreview;
  projects: SpaceOverviewSharedSurfaceProject[];
  selectedItem: SharedSurfaceSelectedItem | null;
  spaceId: string;
  spaceName: string;
}

export const useSpaceOverviewSharedSurfaceRuntime = ({
  calendarShown,
  previewCapture,
  projects,
  selectedItem,
  spaceId,
  spaceName
}: UseSpaceOverviewSharedSurfaceRuntimeOptions) => {
  const projectNames = useMemo<SharedSurfaceProjectNames>(
    () => Object.fromEntries(projects.map((project) => [project.sourceProjectId, project.name])),
    [projects]
  );
  const operationalSurfaces = useSpaceOperationalSurfacesRuntime();
  const operationalSurface = useSpaceOperationalRecords(spaceId);
  const localReminderStates = useLocalReminderStates();
  const today = useWallClock();
  const projectedSurfaces = useMemo(() => {
    const operationalSpace = operationalSurface.space;
    if (!operationalSpace) {
      return { events: [], tasks: [], reminders: [] };
    }
    return projectSharedOperationalSurfaceSpace(operationalSpace, {
      scope: { kind: "space" },
      localReminderStates, referenceDate: today,
      labels: { spaceName, projectNames }
    });
  }, [localReminderStates, operationalSurface.space, projectNames, spaceName, today]);
  const readNotice = useMemo(
    () => spaceOperationalReadNotice(operationalSurface.readState, operationalSurface.unavailableReason),
    [operationalSurface.readState, operationalSurface.unavailableReason]
  );
  const mutationTargets = useMemo<SharedSurfaceTargetOption[]>(
    () => [
      {
        id: `${spaceId}:space`,
        label: spaceName,
        spaceId,
        sourceProjectId: null
      },
      ...projects
        .filter((project) => project.isAccessible)
        .map((project) => ({
          id: `${spaceId}:${project.sourceProjectId}`,
          label: `${spaceName} / ${project.name}`,
          spaceId,
          sourceProjectId: project.sourceProjectId
        }))
    ],
    [projects, spaceId, spaceName]
  );
  const sharedSurfaceContext = useMemo<SharedSurfaceContext>(
    () => ({
      ...createSharedSurfaceContext(
        {
          kind: "space",
          scopeId: spaceId,
          heading: spaceName,
          emptyStateLabel: `Nothing open in ${spaceName}.`,
          selectedItem
        },
        projectedSurfaces,
        readNotice
      ),
      mutationConfig: {
        targets: mutationTargets,
        mutate: operationalSurfaces.mutate,
        previewCapture
      }
    }),
    [
      mutationTargets,
      operationalSurfaces.mutate,
      previewCapture,
      projectedSurfaces,
      readNotice,
      selectedItem,
      spaceId,
      spaceName
    ]
  );

  const sharedSurfaceRuntime = useSharedSurfaceRuntime(sharedSurfaceContext, calendarShown);

  return {
    sharedSurfaceRuntime,
    projectedSurfaces,
    readNotice,
    readState: operationalSurface.readState,
    today
  };
};
