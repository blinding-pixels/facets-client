import type { SpaceOperationalSurfaceCommandStatusDto, SpaceRefusalReasonDto } from "@facets/contracts";
import { isSpaceRefusalReason } from "../failures/spaceRefusalFailure";
import { publicFailureFromUnknown } from "../ipc/publicFailure";
import type { FacetsIpcCommandName } from "../ipc/types";
import { createCorrelationId, sanitizeRoutePattern } from "./sanitize";
import type { DiagnosticEvent } from "./types";

type DiagnosticReporter = (event: DiagnosticEvent) => Promise<void>;
type DiagnosticsMode = "pending" | "compiled" | "disabled";

const MAX_PENDING_EVENTS = 256;
let lostEvents = 0;
let sendCalls = 0;
let sendBytes = 0;
let sendUs = 0;
let sending = false;

let diagnosticsMode: DiagnosticsMode = "pending";
let reporter: DiagnosticReporter | null = null;
let pendingEvents: DiagnosticEvent[] = [];

export const diagnosticsAreCompiled = (): boolean => diagnosticsMode === "compiled";

export const configureDiagnosticsReporter = (nextReporter: DiagnosticReporter): void => {
  reporter = nextReporter;
  flushPendingEvents();
};

export const setDiagnosticsCompiled = (compiled: boolean): void => {
  diagnosticsMode = compiled ? "compiled" : "disabled";

  if (!compiled) {
    pendingEvents = [];
    return;
  }

  flushPendingEvents();
};

export const reportDiagnosticEvent = async (event: DiagnosticEvent): Promise<void> => {
  if (diagnosticsMode === "disabled") { return; }
  if (diagnosticsMode === "compiled" && reporter && event.kind !== "performance.measurement") {
    await sendDiagnosticEvent(event);
    return;
  }
  if (pendingEvents.length === MAX_PENDING_EVENTS) {
    if (__FACETS_PERF_OBSERVERS__) { lostEvents += 1; }
    return;
  }
  pendingEvents.push(event);
  flushPendingEvents();
};

const flushPendingEvents = (): void => {
  if (diagnosticsMode !== "compiled" || !reporter) { return; }
  const observations = pendingEvents.filter(event => event.kind !== "performance.measurement");
  pendingEvents = pendingEvents.filter(event => event.kind === "performance.measurement");
  for (const event of observations) { void sendDiagnosticEvent(event); }
  if (__FACETS_PERF_OBSERVERS__ && !sending && pendingEvents.length > 0) { void drainPendingEvents(); }
};

const sendDiagnosticEvent = async (event: DiagnosticEvent): Promise<void> => {
  if (!reporter) { return; }
  const started = __FACETS_PERF_OBSERVERS__ ? performance.now() : 0;
  if (__FACETS_PERF_OBSERVERS__) {
    sendCalls += 1;
    sendBytes += new TextEncoder().encode(JSON.stringify(event)).byteLength;
  }
  try { await reporter(event); } catch {
    if (__FACETS_PERF_OBSERVERS__) {
      lostEvents += event.kind === "performance.measurement" ? event.measurements.length : 1;
    }
  }
  if (__FACETS_PERF_OBSERVERS__) {
    sendUs += Math.max(0, Math.round((performance.now() - started) * 1000));
  }
};

const isCheckpointEvent = (event: DiagnosticEvent | undefined): boolean =>
  event?.kind === "performance.measurement" && event.measurements.some(value => value.stage === "checkpoint");

const drainPendingEvents = async (): Promise<void> => {
  sending = true;
  try {
    while (diagnosticsMode === "compiled" && reporter && pendingEvents.length > 0) {
      const event = pendingEvents.shift()!;
      if (event.kind === "performance.measurement" && !isCheckpointEvent(event)) {
        let next = pendingEvents[0];
        while (next?.kind === "performance.measurement" && !isCheckpointEvent(next) && event.measurements.length + next.measurements.length <= 64) {
          pendingEvents.shift();
          event.measurements.push(...next.measurements);
          next = pendingEvents[0];
        }
      }
      if (event.kind === "performance.measurement" && isCheckpointEvent(event)) {
        event.measurements[0].lost += lostEvents;
        lostEvents = 0;
        const overhead: DiagnosticEvent = { kind: "performance.measurement", measurements: [{
          ...event.measurements[0], stage: "overhead", durationUs: sendUs, calls: sendCalls, bytes: sendBytes, lost: 0
        }] };
        try { await reporter(overhead); } catch { event.measurements[0].lost += 1; }
      }
      await sendDiagnosticEvent(event);
    }
  } finally { sending = false; }
};

export const reportIpcRejectedInvoke = async (
  command: FacetsIpcCommandName,
  startedAt: number,
  error: unknown,
  origin: "ipc-json-invoke"
): Promise<void> => {
  await reportDiagnosticEvent({
    kind: "ipc.call.failed",
    correlationId: createCorrelationId(),
    command,
    ...(__FACETS_PERF_OBSERVERS__ ? { durationMs: Math.max(0, Math.round(performance.now() - startedAt)) } : {}),
    routePattern: sanitizeRoutePattern(),
    status: "failed",
    errorCategory: "tauri-invoke-rejected",
    messageCode: `${origin}:${publicFailureFromUnknown(error)?.code ?? "unclassified"}`
  });
};

export const reportIpcUndefinedResponse = async (
  command: FacetsIpcCommandName,
  startedAt: number
): Promise<void> => {
  await reportDiagnosticEvent({
    kind: "ipc.call.undefined_response",
    correlationId: createCorrelationId(),
    command,
    ...(__FACETS_PERF_OBSERVERS__ ? { durationMs: Math.max(0, Math.round(performance.now() - startedAt)) } : {}),
    routePattern: sanitizeRoutePattern(),
    status: "undefined",
    errorCategory: "undefined-response",
    messageCode: "ipc-json-undefined-response"
  });
};

export const reportIpcDtoInvalid = async (
  command: FacetsIpcCommandName,
  startedAt: number,
  origin: "ipc-json-dto-invalid"
): Promise<void> => {
  await reportDiagnosticEvent({
    kind: "ipc.call.dto_invalid",
    correlationId: createCorrelationId(),
    command,
    ...(__FACETS_PERF_OBSERVERS__ ? { durationMs: Math.max(0, Math.round(performance.now() - startedAt)) } : {}),
    routePattern: sanitizeRoutePattern(),
    status: "failed",
    errorCategory: "dto-invalid",
    messageCode: origin
  });
};

type OperationalSaveRefusalStatus = Extract<SpaceOperationalSurfaceCommandStatusDto, "denied" | "unavailable">;

type RuntimeErrorOrigin =
  | "web-window-error"
  | "web-unhandled-rejection"
  | "react-caught-render"
  | "react-uncaught-render"
  | "react-recoverable-render"
  | "background-status-subscription"
  | "runtime-status-subscription"
  | "operational-surface-hydration"
  | "operational-surface-save-request"
  | `operational-surface-save-${OperationalSaveRefusalStatus}-${SpaceRefusalReasonDto | "reason-missing" | "reason-unrecognized"}`;

export const reportRuntimeError = (origin: RuntimeErrorOrigin, error: unknown): void => {
  const kind = origin === "web-window-error" ? "web.error"
    : origin === "web-unhandled-rejection" ? "web.unhandled_rejection"
      : origin === "react-caught-render" || origin === "react-uncaught-render" || origin === "react-recoverable-render" ? "react.render_error" : "web.error";
  const category = kind === "web.unhandled_rejection" ? "promise-rejection"
    : kind === "react.render_error" ? "render-error" : "error";

  void reportDiagnosticEvent({
    kind,
    correlationId: createCorrelationId(),
    routePattern: sanitizeRoutePattern(),
    status: "failed",
    errorCategory: category,
    messageCode: `${origin}:${publicFailureFromUnknown(error)?.code ?? "unclassified"}`
  });
};

export const resetDiagnosticsForTests = (): void => {
  diagnosticsMode = "pending";
  reporter = null;
  pendingEvents = [];
  lostEvents = 0;
  sendCalls = 0;
  sendBytes = 0;
  sendUs = 0;
};

const operationalSaveRefusalReports = {
  "local-store-locked": {
    denied: () => reportRuntimeError("operational-surface-save-denied-local-store-locked", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-local-store-locked", undefined),
  },
  "local-store-not-open": {
    denied: () => reportRuntimeError("operational-surface-save-denied-local-store-not-open", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-local-store-not-open", undefined),
  },
  "grant-missing": {
    denied: () => reportRuntimeError("operational-surface-save-denied-grant-missing", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-grant-missing", undefined),
  },
  "grant-revoked": {
    denied: () => reportRuntimeError("operational-surface-save-denied-grant-revoked", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-grant-revoked", undefined),
  },
  "device-revoked": {
    denied: () => reportRuntimeError("operational-surface-save-denied-device-revoked", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-device-revoked", undefined),
  },
  "member-revoked": {
    denied: () => reportRuntimeError("operational-surface-save-denied-member-revoked", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-member-revoked", undefined),
  },
  "space-publish-denied": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-publish-denied", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-publish-denied", undefined),
  },
  "account-deleted": {
    denied: () => reportRuntimeError("operational-surface-save-denied-account-deleted", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-account-deleted", undefined),
  },
  "device-signed-out-of-account": {
    denied: () => reportRuntimeError("operational-surface-save-denied-device-signed-out-of-account", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-device-signed-out-of-account", undefined),
  },
  "account-deletion-pending": {
    denied: () => reportRuntimeError("operational-surface-save-denied-account-deletion-pending", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-account-deletion-pending", undefined),
  },
  "space-joining": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-joining", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-joining", undefined),
  },
  "document-arriving": {
    denied: () => reportRuntimeError("operational-surface-save-denied-document-arriving", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-document-arriving", undefined),
  },
  "documents-not-yet-available": {
    denied: () => reportRuntimeError("operational-surface-save-denied-documents-not-yet-available", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-documents-not-yet-available", undefined),
  },
  "document-full": {
    denied: () => reportRuntimeError("operational-surface-save-denied-document-full", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-document-full", undefined),
  },
  "document-too-large": {
    denied: () => reportRuntimeError("operational-surface-save-denied-document-too-large", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-document-too-large", undefined),
  },
  "document-not-found": {
    denied: () => reportRuntimeError("operational-surface-save-denied-document-not-found", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-document-not-found", undefined),
  },
  "deleted-surface-stream": {
    denied: () => reportRuntimeError("operational-surface-save-denied-deleted-surface-stream", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-deleted-surface-stream", undefined),
  },
  "space-closing": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-closing", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-closing", undefined),
  },
  "space-closed": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-closed", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-closed", undefined),
  },
  "stale-authority": {
    denied: () => reportRuntimeError("operational-surface-save-denied-stale-authority", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-stale-authority", undefined),
  },
  "operational-stream-not-enrolled": {
    denied: () => reportRuntimeError("operational-surface-save-denied-operational-stream-not-enrolled", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-operational-stream-not-enrolled", undefined),
  },
  "authority-transition-in-progress": {
    denied: () => reportRuntimeError("operational-surface-save-denied-authority-transition-in-progress", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-authority-transition-in-progress", undefined),
  },
  "membership-transition-stale": {
    denied: () => reportRuntimeError("operational-surface-save-denied-membership-transition-stale", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-membership-transition-stale", undefined),
  },
  "connection-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-connection-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-connection-required", undefined),
  },
  "sync-service-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-sync-service-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-sync-service-unavailable", undefined),
  },
  "account-link-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-account-link-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-account-link-required", undefined),
  },
  "account-verification-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-account-verification-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-account-verification-required", undefined),
  },
  "owner-authority-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-owner-authority-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-owner-authority-required", undefined),
  },
  "fresh-proof-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-fresh-proof-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-fresh-proof-required", undefined),
  },
  "native-unlock-key-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-native-unlock-key-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-native-unlock-key-required", undefined),
  },
  "invalid-role": {
    denied: () => reportRuntimeError("operational-surface-save-denied-invalid-role", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-invalid-role", undefined),
  },
  "owner-transfer-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-owner-transfer-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-owner-transfer-unavailable", undefined),
  },
  "member-limit-exceeded": {
    denied: () => reportRuntimeError("operational-surface-save-denied-member-limit-exceeded", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-member-limit-exceeded", undefined),
  },
  "subscription-lapsed": {
    denied: () => reportRuntimeError("operational-surface-save-denied-subscription-lapsed", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-subscription-lapsed", undefined),
  },
  "invite-role-conflict": {
    denied: () => reportRuntimeError("operational-surface-save-denied-invite-role-conflict", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-invite-role-conflict", undefined),
  },
  "invite-not-open": {
    denied: () => reportRuntimeError("operational-surface-save-denied-invite-not-open", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-invite-not-open", undefined),
  },
  "space-member-not-found": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-member-not-found", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-member-not-found", undefined),
  },
  "member-return-words-mismatch": {
    denied: () => reportRuntimeError("operational-surface-save-denied-member-return-words-mismatch", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-member-return-words-mismatch", undefined),
  },
  "member-return-request-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-member-return-request-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-member-return-request-unavailable", undefined),
  },
  "display-name-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-display-name-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-display-name-required", undefined),
  },
  "project-order-stale": {
    denied: () => reportRuntimeError("operational-surface-save-denied-project-order-stale", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-project-order-stale", undefined),
  },
  "active-membership-forget-denied": {
    denied: () => reportRuntimeError("operational-surface-save-denied-active-membership-forget-denied", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-active-membership-forget-denied", undefined),
  },
  "space-cleanup-in-progress": {
    denied: () => reportRuntimeError("operational-surface-save-denied-space-cleanup-in-progress", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-space-cleanup-in-progress", undefined),
  },
  "cli-grant-stale": {
    denied: () => reportRuntimeError("operational-surface-save-denied-cli-grant-stale", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-cli-grant-stale", undefined),
  },
  "provider-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-provider-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-provider-unavailable", undefined),
  },
  "store-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-store-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-store-unavailable", undefined),
  },
  "local-storage-full": {
    denied: () => reportRuntimeError("operational-surface-save-denied-local-storage-full", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-local-storage-full", undefined),
  },
  "capture-space-required": {
    denied: () => reportRuntimeError("operational-surface-save-denied-capture-space-required", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-capture-space-required", undefined),
  },
  "capture-date-not-understood": {
    denied: () => reportRuntimeError("operational-surface-save-denied-capture-date-not-understood", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-capture-date-not-understood", undefined),
  },
  "capture-priority-unknown": {
    denied: () => reportRuntimeError("operational-surface-save-denied-capture-priority-unknown", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-capture-priority-unknown", undefined),
  },
  "shell-surface-unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-shell-surface-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-shell-surface-unavailable", undefined),
  },
  "capture-apply-outcome-unknown": {
    denied: () => reportRuntimeError("operational-surface-save-denied-capture-apply-outcome-unknown", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-capture-apply-outcome-unknown", undefined),
  },
  "capture-apply-response-invalid": {
    denied: () => reportRuntimeError("operational-surface-save-denied-capture-apply-response-invalid", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-capture-apply-response-invalid", undefined),
  },
  "unavailable": {
    denied: () => reportRuntimeError("operational-surface-save-denied-unavailable", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-unavailable", undefined),
  },
  "reason-missing": {
    denied: () => reportRuntimeError("operational-surface-save-denied-reason-missing", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-reason-missing", undefined),
  },
  "reason-unrecognized": {
    denied: () => reportRuntimeError("operational-surface-save-denied-reason-unrecognized", undefined),
    unavailable: () => reportRuntimeError("operational-surface-save-unavailable-reason-unrecognized", undefined),
  },
} satisfies Record<SpaceRefusalReasonDto | "reason-missing" | "reason-unrecognized", Record<OperationalSaveRefusalStatus, () => void>>;

export const reportOperationalSaveRefusal = (status: OperationalSaveRefusalStatus, reason: SpaceRefusalReasonDto | null): void => {
  const code = reason === null ? "reason-missing" : isSpaceRefusalReason(reason) ? reason : "reason-unrecognized";
  operationalSaveRefusalReports[code][status]();
};
