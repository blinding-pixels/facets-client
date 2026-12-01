import {
  FACETS_APP_RUNTIME_COMMANDS,
  FACETS_APP_RUNTIME_EVENTS,
  type AppRuntimeSnapshotDto,
  type AppRuntimeUpdatedEventDto,
} from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";

export interface AppRuntimeAdapter {
  queryGeneration: () => Promise<number>;
  querySnapshot: () => Promise<AppRuntimeSnapshotDto>;
  subscribeForegrounded?: (handler: () => void) => Promise<() => void>;
  subscribeUpdated: (
    handler: (event: AppRuntimeUpdatedEventDto) => void,
  ) => Promise<() => void>;
}

export const createAppRuntimeAdapter = (
  ipc: FacetsIpcTransport,
): AppRuntimeAdapter => ({
  queryGeneration: () => ipc.send(FACETS_APP_RUNTIME_COMMANDS.queryGeneration, undefined),
  querySnapshot: () =>
    ipc.send(FACETS_APP_RUNTIME_COMMANDS.querySnapshot, undefined),
  subscribeForegrounded: async (handler) => {
    if (typeof window === "undefined" || typeof document === "undefined") {
      return () => undefined;
    }

    const handleForegrounded = () => {
      if (document.visibilityState === "visible") {
        handler();
      }
    };

    window.addEventListener("focus", handleForegrounded);
    document.addEventListener("visibilitychange", handleForegrounded);
    return () => {
      window.removeEventListener("focus", handleForegrounded);
      document.removeEventListener("visibilitychange", handleForegrounded);
    };
  },
  subscribeUpdated: async (handler) => {
    if (!ipc.subscribe) {
      return () => undefined;
    }

    return ipc.subscribe(FACETS_APP_RUNTIME_EVENTS.updated, handler);
  },
});
