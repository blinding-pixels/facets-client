import type { DiagnosticsStatusDto } from "../runtime";
import type { PerformanceMeasurement } from "./performanceMeasurements";

export type DiagnosticEventKind =
  | "web.editor.observation"
  | "ipc.call.dto_invalid"
  | "ipc.call.failed"
  | "ipc.call.undefined_response"
  | "web.error"
  | "web.unhandled_rejection"
  | "react.render_error";

export type DiagnosticErrorCategory =
  | "editor-selection-diverged"
  | "editor-selection-inspection-failed"
  | "dto-invalid"
  | "error"
  | "promise-rejection"
  | "render-error"
  | "tauri-invoke-rejected"
  | "undefined-response"
  | "unknown";

export interface ErrorDiagnosticEvent {
  kind: DiagnosticEventKind;
  correlationId: string;
  command?: string;
  durationMs?: number;
  routePattern?: string;
  scopeKind?: "home" | "space" | "project";
  status: "failed" | "undefined" | DocumentEditorDiagnosticStatus;
  errorCategory?: DiagnosticErrorCategory;
  messageCode: string;
}

export interface ObservabilityInstallResult {
  dispose: () => void;
  status: DiagnosticsStatusDto;
}

export interface ObservabilityInstallOptions {
  status: DiagnosticsStatusDto;
}

export type DocumentEditorDiagnosticStatus =
  | "aligned-start"
  | "aligned-away"
  | "aligned-range"
  | "dom-missing"
  | "dom-outside"
  | "selection-diverged"
  | "unfocused"
  | "inspection-failed"
  | "sample-limit-reached";

export type DiagnosticEvent = ErrorDiagnosticEvent | {
  kind: "performance.measurement";
  measurements: PerformanceMeasurement[];
};
