import { useCallback, useLayoutEffect, useRef } from "react";
import type { FacetsIpcCommandName } from "../ipc/types";
import { diagnosticsAreCompiled, reportDiagnosticEvent } from "./reporter";

export type MeasurementCommand =
  | "app_open" | "unlock" | "home" | "app_runtime_snapshot" | "space_read_model"
  | "space_operational_data" | "space_files" | "project_files" | "files_tree"
  | "project_document_list" | "large_document" | "search" | "diagnostics";
export type MeasurementStage =
  | "ipc_roundtrip" | "request_to_commit" | "request_to_paint" | "startup_to_locked"
  | "receipt_to_commit" | "receipt_to_paint" | "startup_to_ready" | "unlock_to_ready" | "checkpoint" | "overhead";
export type MeasurementOutcome = "success" | "refused" | "failed" | "cancelled" | "incomplete";
type ReadSettlement = { response: unknown } | { error: unknown };

export interface PerformanceMeasurement {
  schemaVersion: 1;
  kind: "performance.measurement";
  command: MeasurementCommand;
  stage: MeasurementStage;
  outcome: MeasurementOutcome;
  durationUs: number | null;
  transport: "tauri" | "web";
  calls: number;
  rows: number;
  bytes: number;
  lost: number;
}

const READ_COMMANDS: Partial<Record<FacetsIpcCommandName, MeasurementCommand>> = {
  facets_vault_unlock: "unlock",
  facets_home_read_model_query: "home",
  facets_app_runtime_snapshot_query: "app_runtime_snapshot",
  facets_spaces_read_model_query: "space_read_model",
  facets_space_operational_surfaces_load: "space_operational_data",
  facets_files_query_space_files: "space_files",
  facets_files_query_project_files: "project_files",
  facets_files_query_tree: "files_tree",
  facets_documents_list_project_documents: "project_document_list",
  facets_documents_get_project_document: "large_document",
  facets_search_query: "search"
};

interface ReadObservation {
  command: MeasurementCommand;
  started: number;
  settled: boolean;
  received: number;
}

const MAX_OPEN_READS = 64;
const openReads = new Set<ReadObservation>();
let bootstrapStarted: number | null = null;
let startupLocked = false;
let lockedCommittedAt: number | null = null;
let readyCommittedAt: number | null = null;
let startupReady = false;

const perfRecordPerformanceMeasurement = (
  command: MeasurementCommand,
  stage: MeasurementStage,
  started: number,
  outcome: MeasurementOutcome = "success",
  lost = 0,
  endedAt = performance.now()
): void => {
  if (!diagnosticsAreCompiled()) {
    return;
  }
  const measurement: PerformanceMeasurement = {
    schemaVersion: 1,
    kind: "performance.measurement",
    command,
    stage,
    outcome,
    transport: stage === "ipc_roundtrip" ? "tauri" : "web",
    durationUs: Math.max(0, Math.round((endedAt - started) * 1000)),
    calls: 1,
    rows: 0,
    bytes: 0,
    lost
  };
  void reportDiagnosticEvent({ kind: "performance.measurement", measurements: [measurement] });
};

const perfBeginReadObservation = (ipcCommand: FacetsIpcCommandName): ReadObservation | null => {
  const command = READ_COMMANDS[ipcCommand];
  if (!diagnosticsAreCompiled() || !command) {
    return null;
  }
  if (openReads.size === MAX_OPEN_READS) {
    const oldest = openReads.values().next().value as ReadObservation;
    recordPerformanceMeasurement(oldest.command, "request_to_commit", oldest.started, "incomplete", 1);
    openReads.delete(oldest);
  }
  const observation: ReadObservation = {
    command, started: performance.now(), received: 0, settled: false
  };
  openReads.add(observation);
  return observation;
};

const readSettlementOutcome = (settlement: ReadSettlement): MeasurementOutcome => {
  if ("error" in settlement) {
    const { error } = settlement;
    return error !== null && typeof error === "object" && "name" in error && error.name === "AbortError" ? "cancelled" : "failed";
  }
  const { response } = settlement;
  const refused = response !== null && typeof response === "object" && (
    ("unavailableReason" in response && response.unavailableReason != null) ||
    ("status" in response && response.status === "unavailable") ||
    ("degradedSurfaces" in response && Array.isArray(response.degradedSurfaces) && response.degradedSurfaces.length > 0) ||
    ("surfaces" in response && Array.isArray(response.surfaces) && response.surfaces.some(surface => surface.unavailableReason != null))
  );
  return refused ? "refused" : "success";
};

const perfSettleReadObservation = (
  observation: ReadObservation | null,
  settlement: ReadSettlement
): void => {
  if (!observation || observation.settled) {
    return;
  }
  const outcome = readSettlementOutcome(settlement);
  observation.settled = true;
  observation.received = performance.now();
  recordPerformanceMeasurement(observation.command, "ipc_roundtrip", observation.started, outcome);
  if (outcome !== "success") {
    openReads.delete(observation);
  }
};

const perfCommitReadObservations = (commands: readonly MeasurementCommand[]): void => {
  if (!diagnosticsAreCompiled()) {
    return;
  }
  for (const command of commands) {
    const reads = [...openReads].filter((read) => read.command === command);
    if (reads.some((read) => !read.settled) || reads.length === 0) {
      continue;
    }
    const latest = reads[reads.length - 1];
    for (const read of reads) {
      openReads.delete(read);
      recordPerformanceMeasurement(command, "request_to_commit", read.started,
        read === latest ? "success" : "incomplete");
    }
    recordPerformanceMeasurement(command, "receipt_to_commit", latest.received);
    requestAnimationFrame(() => requestAnimationFrame(() => {
      recordPerformanceMeasurement(command, "request_to_paint", latest.started);
      recordPerformanceMeasurement(command, "receipt_to_paint", latest.received);
    }));
  }
};

const usePerfReadMeasurementCommit = (
  commands: readonly MeasurementCommand[],
  ready: boolean
): ((element: HTMLElement | null) => void) => {
  const ref = useRef<HTMLElement>(null);
  const attach = useCallback((element: HTMLElement | null) => { ref.current = element; }, []);
  useLayoutEffect(() => {
    if (ready && ref.current && !ref.current.closest("[hidden]")) {
      commitReadObservations(commands);
      perfMarkReadyScreen();
    }
  });
  return attach;
};

const perfStartPerformanceBootstrap = (): void => {
  bootstrapStarted = performance.now();
};

const perfFlushPerformanceBootstrap = (): void => {
  if (bootstrapStarted === null || !diagnosticsAreCompiled()) { return; }
  if (!startupLocked && lockedCommittedAt !== null) {
    startupLocked = true;
    recordPerformanceMeasurement("app_open", "startup_to_locked", bootstrapStarted, "success", 0, lockedCommittedAt);
  }
  if (!startupReady && readyCommittedAt !== null) {
    startupReady = true;
    recordPerformanceMeasurement("app_open", "startup_to_ready", bootstrapStarted, "success", 0, readyCommittedAt);
  }
};

const perfMarkLockedScreen = (): void => {
  if (bootstrapStarted === null) { return; }
  lockedCommittedAt ??= performance.now();
  flushPerformanceBootstrap();
};

const perfMarkReadyScreen = (): void => {
  if (bootstrapStarted !== null) { readyCommittedAt ??= performance.now(); }
  flushPerformanceBootstrap();
  const unlocks = [...openReads].filter((read) => read.command === "unlock" && read.settled);
  for (const read of unlocks) {
    openReads.delete(read);
    recordPerformanceMeasurement("unlock", "unlock_to_ready", read.started);
  }
};

const perfCheckpointPerformanceMeasurements = (): void => {
  for (const read of openReads) {
    recordPerformanceMeasurement(read.command, "request_to_commit", read.started, "incomplete");
  }
  openReads.clear();
  recordPerformanceMeasurement("diagnostics", "checkpoint", performance.now());
};

const perfResetPerformanceMeasurements = (): void => {
  openReads.clear();
  bootstrapStarted = null;
  startupLocked = false;
  startupReady = false;
  lockedCommittedAt = null;
  readyCommittedAt = null;
};

const ignoreMeasurementCommit = (): void => undefined;

const recordPerformanceMeasurement: typeof perfRecordPerformanceMeasurement = __FACETS_PERF_OBSERVERS__
  ? perfRecordPerformanceMeasurement
  : () => undefined;
export const beginReadObservation: typeof perfBeginReadObservation = __FACETS_PERF_OBSERVERS__
  ? perfBeginReadObservation
  : () => null;
export const settleReadObservation: typeof perfSettleReadObservation = __FACETS_PERF_OBSERVERS__
  ? perfSettleReadObservation
  : () => undefined;
export const commitReadObservations: typeof perfCommitReadObservations = __FACETS_PERF_OBSERVERS__
  ? perfCommitReadObservations
  : () => undefined;
export const useReadMeasurementCommit: typeof usePerfReadMeasurementCommit = __FACETS_PERF_OBSERVERS__
  ? usePerfReadMeasurementCommit
  : () => ignoreMeasurementCommit;
export const startPerformanceBootstrap: typeof perfStartPerformanceBootstrap = __FACETS_PERF_OBSERVERS__
  ? perfStartPerformanceBootstrap
  : () => undefined;
export const flushPerformanceBootstrap: typeof perfFlushPerformanceBootstrap = __FACETS_PERF_OBSERVERS__
  ? perfFlushPerformanceBootstrap
  : () => undefined;
export const markLockedScreen: typeof perfMarkLockedScreen = __FACETS_PERF_OBSERVERS__
  ? perfMarkLockedScreen
  : () => undefined;
export const checkpointPerformanceMeasurements: typeof perfCheckpointPerformanceMeasurements = __FACETS_PERF_OBSERVERS__
  ? perfCheckpointPerformanceMeasurements
  : () => undefined;
export const resetPerformanceMeasurements: typeof perfResetPerformanceMeasurements = __FACETS_PERF_OBSERVERS__
  ? perfResetPerformanceMeasurements
  : () => undefined;
