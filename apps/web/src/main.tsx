import { startPerformanceBootstrap } from "./platform/observability/performanceMeasurements";
import React from "react";
import { createRoot } from "react-dom/client";
import "@facets/ui/styles.css";
import { reportRuntimeError } from "./platform/observability";
import { App } from "./app/App";
import { suppressWebContextMenu } from "./app/bootstrap/suppressWebContextMenu";

if (import.meta.env.PROD) {
  suppressWebContextMenu();
}

startPerformanceBootstrap();

createRoot(document.getElementById("root") as HTMLElement, {
  onCaughtError: (error) => reportRuntimeError("react-caught-render", error),
  onUncaughtError: (error) => reportRuntimeError("react-uncaught-render", error),
  onRecoverableError: (error) => reportRuntimeError("react-recoverable-render", error)
}).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
