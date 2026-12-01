export type {
  AppRuntimeDegradedSurfaceDto,
  AppRuntimeSnapshotDto,
  AppRuntimeSurfaceDto,
  AppRuntimeSurfaceSnapshotDto,
  AppRuntimeUnavailableReasonDto,
  AppRuntimeUpdatedEventDto,
} from "../generated/app-runtime";

export const FACETS_APP_RUNTIME_COMMANDS = {
  queryGeneration: "facets_app_runtime_generation_query",
  querySnapshot: "facets_app_runtime_snapshot_query",
} as const;

export const FACETS_APP_RUNTIME_EVENTS = {
  updated: "facets://app-runtime-updated",
} as const;
