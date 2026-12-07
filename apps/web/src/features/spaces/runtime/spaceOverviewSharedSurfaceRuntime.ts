import { useLocalReminderStates } from "../../../platform/runtime";
import { useMemo } from "react";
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
import { useWallClock } from "../../../platform/runtime";
import { spaceOperationalReadNotice } from "./spaceOperationalReadNotice";

interface SpaceOverviewSharedSurfaceProject {
  sourceProjectId: string;
  name: string;
  isAccessible: boolean;
}

interface UseSpaceOverviewSharedSurfaceRuntimeOptions {
  calendarShown: boolean;
  projects: SpaceOverviewSharedSurfaceProject[];
  selectedItem: SharedSurfaceSelectedItem | null;
  spaceId: string;
  spaceName: string;
}

export const useSpaceOverviewSharedSurfaceRuntime = ({
  calendarShown,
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
      mutate: operationalSurfaces.mutate
    }),
    [
      operationalSurfaces.mutate,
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
