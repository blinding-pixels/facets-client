import type { SharedOperationalSurfaceProjectedSource } from "../operationalRecordsProjection";
import type {
  SharedSurfaceContext,
  SharedSurfaceContextBase,
  SharedSurfaceUnreadNotice,
  SharedSurfaceUnreadPanel
} from "../types";

const unreadPanel = (surface: string, unread: SharedSurfaceUnreadNotice): SharedSurfaceUnreadPanel => ({
  title: unread.reading ? surface : `${surface} unavailable`,
  copy: unread.copy
});

export const createSharedSurfaceContext = (
  base: SharedSurfaceContextBase,
  source: SharedOperationalSurfaceProjectedSource,
  unread: SharedSurfaceUnreadNotice | null
): Omit<SharedSurfaceContext, "mutationConfig"> => ({
  ...base,
  calendarSource: {
    context: base.kind,
    events: unread ? [] : source.events,
    unread: unread ? unreadPanel("Calendar", unread) : null
  },
  taskSource: unread
    ? { kind: "deferred", ...unreadPanel("Tasks", unread) }
    : { kind: "available", records: source.tasks },
  reminderSource: unread
    ? { kind: "deferred", ...unreadPanel("Reminders", unread) }
    : { kind: "available", records: source.reminders }
});
