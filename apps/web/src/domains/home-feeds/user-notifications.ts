import type { HomeReadModelNotificationDto, HomeReadModelNotificationSummaryDto } from "@facets/contracts";
import { compareIsoDesc, relativeDateTimeLabel } from "../home-read-model";
import type { UserNotificationFeedRow } from "./types";

export const projectUserNotificationRows = (
  rows: HomeReadModelNotificationDto[],
  referenceDate: Date
): UserNotificationFeedRow[] =>
  rows
    .map((row) => ({
      id: row.notificationId,
      title: notificationTitle(row.reason),
      summary: notificationSummary(row.summary),
      createdAt: row.createdAt,
      timestampText: relativeDateTimeLabel(row.createdAt, referenceDate) ?? row.createdAt,
      read: Boolean(row.readAt),
      spaceId: row.spaceId
    }))
    .sort((left, right) => compareIsoDesc(left.createdAt, right.createdAt) || left.id.localeCompare(right.id));

const notificationTitle = (reason: string): string =>
  reason
    .split(/[-_\s]+/)
    .filter(Boolean)
    .map((part) => `${part.slice(0, 1).toUpperCase()}${part.slice(1)}`)
    .join(" ") || "Notification";

const notificationSummary = (summary: HomeReadModelNotificationSummaryDto): string =>
  summary.title ?? summary.body ?? "";
