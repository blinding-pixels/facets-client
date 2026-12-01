import type {
  AppRuntimeSnapshotDto,
  QueryHomeReadModelResponseDto
} from "@facets/contracts";
import { reconcileArrayByKey, reconcileNullableRecord } from "../../platform/runtime/readModelReconciliation";
import { reconcileSpacesReadModelSnapshot } from "../../features/spaces/runtime/routeDataReconciliation";

export const reconcileAppRuntimeSnapshot = (
  current: AppRuntimeSnapshotDto | null,
  next: AppRuntimeSnapshotDto
): AppRuntimeSnapshotDto => {
  if (!current) {
    return next;
  }

  const home = reconcileHomeReadModelSnapshot(current.home, next.home);
  const profile = reconcileNullableRecord(current.profile, next.profile);
  const spaces = reconcileSpacesReadModelSnapshot(current.spaces, next.spaces);
  const degradedSurfaces = reconcileArrayByKey(
    current.degradedSurfaces,
    next.degradedSurfaces,
    (surface) => surface.surface
  );

  if (
    current.generation === next.generation &&
    home === current.home &&
    profile === current.profile &&
    spaces === current.spaces &&
    degradedSurfaces === current.degradedSurfaces
  ) {
    return current;
  }

  return {
    generation: next.generation,
    profile,
    spaces,
    home,
    degradedSurfaces
  };
};

export const reconcileHomeReadModelSnapshot = (
  current: QueryHomeReadModelResponseDto | null | undefined,
  next: QueryHomeReadModelResponseDto | null
): QueryHomeReadModelResponseDto | null => {
  if (!next) {
    return null;
  }
  if (!current) {
    return next;
  }

  const notifications = reconcileArrayByKey(
    current.notifications,
    next.notifications,
    (notification) => notification.notificationId
  );
  const quickThoughts = reconcileArrayByKey(
    current.quickThoughts,
    next.quickThoughts,
    (thought) => thought.thoughtId
  );

  if (
    notifications === current.notifications &&
    quickThoughts === current.quickThoughts
  ) {
    return current;
  }

  return { notifications, quickThoughts };
};
