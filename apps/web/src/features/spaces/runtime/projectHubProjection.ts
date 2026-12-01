import { zonedDateKey } from "../../../domains/date-time";
import type {
  ProjectHubActivityClusterViewModel,
  ProjectHubActivityType,
  ProjectHubNotificationInput,
  ProjectHubState,
  SpaceMemberViewModel,
  SpaceTimelineItemViewModel
} from "../types";
import type { SharedSurfaceUnreadNotice } from "../../shared-surfaces";
import { relativeDateLabel } from "../../../domains/home-read-model";
import { UNDATED_TIMELINE_LABEL } from "./spaceOperationalTimeline";

type ProjectHubTimelineItem = SpaceTimelineItemViewModel;

interface BuildProjectHubStateInput {
  activeFilter?: "all" | ProjectHubActivityType;
  members: SpaceMemberViewModel[];
  notifications: ProjectHubNotificationInput[];
  projectHref: string;
  referenceDate: Date;
  sourceProjectId: string | null;
  spaceId: string;
  timelineItems: SpaceTimelineItemViewModel[];
  timelineUnread: SharedSurfaceUnreadNotice | null;
}

const surfaceByActivityType: Record<ProjectHubActivityType, string> = {
  event: "calendar",
  reminder: "reminders",
  task: "tasks"
};

export const buildProjectHubState = ({
  activeFilter = "all",
  members,
  notifications,
  projectHref,
  referenceDate,
  sourceProjectId,
  spaceId,
  timelineItems,
  timelineUnread
}: BuildProjectHubStateInput): ProjectHubState => {
  const projectScopedTimelineItems = sourceProjectId
    ? timelineItems.filter((item) => item.sourceProjectId === sourceProjectId)
    : [];
  const visibleTimelineItems = projectScopedTimelineItems.filter(
    (item) => activeFilter === "all" || item.itemType === activeFilter
  );

  return {
    activity: {
      activeFilter,
      clusters: clusterTimelineItems(visibleTimelineItems, projectHref, referenceDate),
      unread: timelineUnread
    },
    members: {
      heading: "Space members",
      items: members.map((member) => ({
        id: member.id,
        accessLabel: "Space roster",
        email: member.email,
        name: member.name,
        pictureDataUrl: member.pictureDataUrl,
        role: member.role
      })),
      unavailableReason: null
    },
    unreadNotifications: {
      items: sourceProjectId
        ? notifications
            .filter(
              (notification) =>
                !notification.read &&
                notification.spaceId === spaceId &&
                notification.sourceProjectId === sourceProjectId
            )
            .map((notification) => ({
              id: notification.id,
              routePath: notification.routePath ?? null,
              summary: notification.summary ?? null,
              timestampText: notification.timestampText ?? "",
              title: notification.title
            }))
        : [],
      unavailableReason: null
    }
  };
};

const clusterTimelineItems = (
  items: ProjectHubTimelineItem[],
  projectHref: string,
  referenceDate: Date
): ProjectHubActivityClusterViewModel[] => {
  const clusters = new Map<string, ProjectHubActivityClusterViewModel>();

  for (const item of [...items].sort(compareTimelineItems)) {
    const parsed = parseTimestamp(item.timestamp);
    const clusterId = parsed ? localDateKey(parsed) : "undated";
    const cluster = clusters.get(clusterId) ?? {
      id: clusterId,
      label: relativeDateLabel(item.timestamp, referenceDate) ?? UNDATED_TIMELINE_LABEL,
      items: []
    };
    cluster.items.push({
      id: item.id,
      itemType: item.itemType,
      label: item.label,
      routePath: buildProjectSurfaceHref(projectHref, item.itemType),
      timestamp: item.timestamp,
      timestampText: item.timestampText
    });
    clusters.set(clusterId, cluster);
  }

  return [...clusters.values()];
};

const compareTimelineItems = (left: ProjectHubTimelineItem, right: ProjectHubTimelineItem): number => {
  const leftTime = parseTimestamp(left.timestamp)?.getTime() ?? Number.NEGATIVE_INFINITY;
  const rightTime = parseTimestamp(right.timestamp)?.getTime() ?? Number.NEGATIVE_INFINITY;
  if (rightTime !== leftTime) {
    return rightTime - leftTime;
  }
  return right.id.localeCompare(left.id);
};

const buildProjectSurfaceHref = (projectHref: string, itemType: ProjectHubActivityType): string => {
  const params = new URLSearchParams();
  params.set("surface", surfaceByActivityType[itemType]);
  return `${projectHref}?${params.toString()}`;
};

const parseTimestamp = (value: string): Date | null => {
  const parsed = new Date(value);
  return Number.isFinite(parsed.getTime()) ? parsed : null;
};

const localDateKey = (date: Date): string => zonedDateKey(date);
