import type { SharedSurfaceUnreadNotice, SpaceOperationalSurfaceReadState } from "../../shared-surfaces";
import { isSpaceRefusalReason, spaceRefusalFailure } from "../../../platform/failures";

export const SPACE_OPERATIONAL_UNREAD_COPY: Record<Exclude<SpaceOperationalSurfaceReadState, "ready">, string> = {
  loading: "Reading this Space's tasks, events, and reminders.",
  failed: "Facets couldn't read this Space's tasks, events, and reminders.",
  unavailable: "This Space's tasks, events, and reminders can't be read right now."
};

export const spaceOperationalReadNotice = (
  readState: SpaceOperationalSurfaceReadState,
  unavailableReason: string | null
): SharedSurfaceUnreadNotice | null => {
  if (isSpaceRefusalReason(unavailableReason)) {
    const refusal = spaceRefusalFailure(unavailableReason);
    return { reading: false, copy: refusal.words };
  }
  if (readState === "ready") {
    return null;
  }
  return { reading: readState === "loading", copy: SPACE_OPERATIONAL_UNREAD_COPY[readState] };
};
