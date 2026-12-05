import { zonedDateKey } from "../../../domains/date-time";
import type {
  ProjectHubActivityClusterViewModel,
  ProjectHubActivityType,
  ProjectHubNotificationInput,
  ProjectHubState,
  ProjectTimelineSourceItem,
  SpaceMemberViewModel,
  SpaceTimelineItemViewModel
} from "../types";
import type { SharedSurfaceUnreadNotice } from "../../shared-surfaces";
import { relativeDateLabel } from "../../../domains/home-read-model";
import { UNDATED_TIMELINE_LABEL } from "./spaceOperationalTimeline";

type ProjectHubTimelineItem = ProjectHubActivityClusterViewModel["items"][number];

interface BuildProjectHubStateInput {
  activeFilter?: "all" | ProjectHubActivityType;
  documents?: ProjectTimelineSourceItem[];
  files?: ProjectTimelineSourceItem[];
  filesUnread?: string | null;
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
  task: "tasks",
  document: "documents",
  file: "files"
};

const routeParamByActivityType: Partial<Record<ProjectHubActivityType, string>> = {
  document: "documentId",
  file: "fileId"
};

export const buildProjectHubState = ({
  activeFilter = "all",
  documents = [],
  files = [],
  filesUnread = null,
  members,
  notifications,
  projectHref,
  referenceDate,
  sourceProjectId,
  spaceId,
  timelineItems,
  timelineUnread
}: BuildProjectHubStateInput): ProjectHubState => {
  const fileEntries = (itemType: "document" | "file", inputs: ProjectTimelineSourceItem[]): ProjectHubTimelineItem[] =>
    inputs.map((input) => ({
      id: `timeline-${itemType}:${input.id}`,
      itemType,
      label: input.label,
      routePath: buildProjectSurfaceHref(projectHref, itemType, input.id),
      timestamp: input.updatedOn ?? "",
      timestampText: relativeDateLabel(input.updatedOn, referenceDate) ?? UNDATED_TIMELINE_LABEL
    }));
  const projectTimelineItems: ProjectHubTimelineItem[] = sourceProjectId
    ? [
        ...timelineItems
          .filter((item) => item.sourceProjectId === sourceProjectId)
          .map((item) => ({
            id: item.id,
            itemType: item.itemType,
            label: item.label,
            routePath: buildProjectSurfaceHref(projectHref, item.itemType),
            timestamp: item.timestamp,
            timestampText: item.timestampText
          })),
        ...fileEntries("document", documents),
        ...fileEntries("file", files)
      ]
    : [];
  const visibleTimelineItems = projectTimelineItems.filter(
    (item) => activeFilter === "all" || item.itemType === activeFilter
  );

  return {
    activity: {
      activeFilter,
      clusters: clusterTimelineItems(visibleTimelineItems, referenceDate),
      unread: timelineUnread,
      filesUnread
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
    cluster.items.push(item);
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

const buildProjectSurfaceHref = (projectHref: string, itemType: ProjectHubActivityType, id?: string): string => {
  const params = new URLSearchParams();
  params.set("surface", surfaceByActivityType[itemType]);
  const routeParam = routeParamByActivityType[itemType];
  if (routeParam && id) {
    params.set(routeParam, id);
  }
  return `${projectHref}?${params.toString()}`;
};

const parseTimestamp = (value: string): Date | null => {
  const parsed = new Date(value);
  return Number.isFinite(parsed.getTime()) ? parsed : null;
};

const localDateKey = (date: Date): string => zonedDateKey(date);
