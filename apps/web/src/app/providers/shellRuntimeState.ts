import type {
  QueryHomeReadModelResponseDto,
  QuerySpacesReadModelResponseDto,
  ShellSpaceItem
} from "@facets/contracts";
import { relativeDateTimeLabel } from "../../domains/home-read-model";
import { shellSpaceFromReadModel } from "../../platform/read-models";
import { spaceBillingFieldsFromReadModel } from "../../features/spaces/runtime/spaceBillingFields";
import { shellNotificationFromHomeNotification, type ShellNotification } from "../shell/notifications";
import type { QuickThought } from "../shell/quick-thoughts";

export const mapShellNotifications = (
  snapshot: QueryHomeReadModelResponseDto | null,
  referenceDate: Date
): ShellNotification[] =>
  Array.from(
    new Map(
      (snapshot?.notifications ?? []).map((notification) => [
        notification.notificationId,
        shellNotificationFromHomeNotification(notification, referenceDate)
      ])
    ).values()
  );

export const mapShellQuickThoughts = (
  snapshot: QueryHomeReadModelResponseDto | null,
  referenceDate: Date
): QuickThought[] =>
  [...(snapshot?.quickThoughts ?? [])]
    .sort((left, right) => right.createdAt.localeCompare(left.createdAt))
    .map((thought) => ({
      id: thought.thoughtId,
      text: thought.text,
      createdAtText: relativeDateTimeLabel(thought.createdAt, referenceDate) ?? ""
    }));

export const mapShellSpaces = (
  snapshot: QuerySpacesReadModelResponseDto | null
): ShellSpaceItem[] =>
  (snapshot?.spaces ?? []).map((space) => ({
    ...shellSpaceFromReadModel(space),
    ...spaceBillingFieldsFromReadModel(space)
  }));
