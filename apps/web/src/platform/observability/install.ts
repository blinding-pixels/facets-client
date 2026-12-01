import { checkpointPerformanceMeasurements, resetPerformanceMeasurements, flushPerformanceBootstrap } from "./performanceMeasurements";
import { reportRuntimeError, setDiagnosticsCompiled } from "./reporter";
import type { ObservabilityInstallOptions, ObservabilityInstallResult } from "./types";

let installed = false;

const errorListener = (event: ErrorEvent): void => {
  reportRuntimeError("web-window-error", event.error ?? event.message);
};

const rejectionListener = (event: PromiseRejectionEvent): void => {
  reportRuntimeError("web-unhandled-rejection", event.reason);
};

export const installObservability = async ({
  status
}: ObservabilityInstallOptions): Promise<ObservabilityInstallResult> => {
  setDiagnosticsCompiled(status.compiled);
  if (status.compiled) { flushPerformanceBootstrap(); } else { resetPerformanceMeasurements(); }

  if (status.compiled && !installed) {
    if (__FACETS_PERF_OBSERVERS__) {
      window.addEventListener("pagehide", checkpointPerformanceMeasurements);
      window.addEventListener("facets-performance-checkpoint", checkpointPerformanceMeasurements);
    }
    window.addEventListener("error", errorListener);
    window.addEventListener("unhandledrejection", rejectionListener);
    installed = true;
  }

  if (!status.compiled && installed) {
    disposeObservability();
  }

  return {
    dispose: disposeObservability,
    status
  };
};

export const disposeObservability = (): void => {
  resetPerformanceMeasurements();
  setDiagnosticsCompiled(false);

  if (!installed) {
    return;
  }

  if (__FACETS_PERF_OBSERVERS__) {
    window.removeEventListener("pagehide", checkpointPerformanceMeasurements);
    window.removeEventListener("facets-performance-checkpoint", checkpointPerformanceMeasurements);
  }
  window.removeEventListener("error", errorListener);
  window.removeEventListener("unhandledrejection", rejectionListener);
  installed = false;
};

export const resetObservabilityForTests = (): void => {
  disposeObservability();
  setDiagnosticsCompiled(false);
};
