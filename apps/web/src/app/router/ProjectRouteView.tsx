import { useEffect } from "react";
import { UnavailableShellState } from "../shell/states/UnavailableShellState";
import { useShellRuntime } from "../providers/ShellProvider";
import { ProjectFilesSurface, useProjectFilesRuntime } from "../../features/files";
import { useProjectRouteState } from "./projectRouteState";
import {
  ProjectDocumentSurface,
  ProjectDocumentsSurface,
  useProjectDocumentRuntime,
  useProjectDocumentsRuntime
} from "../../features/documents";
import { ProjectScreen, useProjectRouteRuntime } from "../../features/spaces";
import type { SharedSurfaceSelectedItem } from "../../features/shared-surfaces";
import { useRouteReadyFocus } from "./routeReadyFocus";
import { useProjectTimelineSources } from "./projectTimelineSources";
import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useSidebarFocus } from "../shell/AppShell/sidebar";
import { useMenuShortcut } from "./useMenuShortcut";
import { useClaimMenuShortcuts } from "./menuShortcutClaims";

interface ProjectRouteViewProps {
  navigate: (href: string, options?: { replace?: boolean }) => void;
  onShellTitleChange: (title: string) => void;
  requestedProjectId: string | null;
  spaceId: string;
}

export const ProjectRouteView = ({
  navigate,
  onShellTitleChange,
  requestedProjectId,
  spaceId
}: ProjectRouteViewProps) => {
  const {
    generation: appRuntimeGeneration,
    retractedAtBySpaceId,
    spacesSnapshot
  } = useAppRuntime();
  const routeState = useProjectRouteState();
  const {
    markNotificationRead,
    notifications,
    refresh,
    reportStatus,
    submitCapture
  } = useShellRuntime();
  const timelineSources = useProjectTimelineSources(
    spaceId,
    requestedProjectId,
    spacesSnapshot?.projects.find((project) => project.spaceId === spaceId && project.sourceProjectId === requestedProjectId)?.name ?? "Project",
    routeState.activeSurface === "project-hub"
  );
  const runtime = useProjectRouteRuntime({
    spacesSnapshot,
    activeSurface: routeState.activeSurface,
    markNotificationRead,
    navigate,
    notifications,
    refreshShell: refresh,
    reportStatus,
    requestedProjectId,
    selectedItem: selectedSharedItemForProjectRoute(routeState.activeSurface, routeState.activeItemId),
    setActiveSurface: routeState.setActiveSurface,
    submitCapture,
    spaceId,
    timelineSources
  });
  useRouteReadyFocus(
    runtime.status === "ready",
    `project:${spaceId}:${requestedProjectId ?? "missing"}`,
  );

  const shellTitle =
    runtime.status === "ready"
      ? runtime.runtime.unavailableState?.heading ?? runtime.runtime.activeProjectName ?? "Project"
      : runtime.contextLabel;

  useEffect(() => {
    onShellTitleChange(shellTitle);
  }, [onShellTitleChange, shellTitle]);

  const readyRuntime = runtime.status === "ready" ? runtime.runtime : null;
  const documentsSurfaceActive = routeState.activeSurface === "documents";
  const filesSurfaceActive = routeState.activeSurface === "files";
  const documentsRuntime = useProjectDocumentsRuntime({
    target: readyRuntime?.documentsTarget ?? null,
    selectedDocumentId: documentsSurfaceActive ? routeState.activeDocumentId : null,
    onSelectDocument: documentsSurfaceActive ? routeState.setActiveDocumentId : undefined
  });
  const activeDocumentRuntime = useProjectDocumentRuntime({
    hostGeneration: appRuntimeGeneration,
    shown: documentsSurfaceActive,
    readOnly: readyRuntime?.canPublish !== true,
    hostRetractedAt: retractedAtBySpaceId[spaceId],
    target: documentsRuntime.activeDocumentTarget
  });
  const documentExportReady =
    documentsSurfaceActive &&
    readyRuntime !== null &&
    !readyRuntime.isReadOnly &&
    activeDocumentRuntime.status === "ready" &&
    !activeDocumentRuntime.fileBusy;
  useClaimMenuShortcuts(documentExportReady ? ["export-markdown", "export-pdf", "export-word"] : []);
  useMenuShortcut("export-markdown", () => documentExportReady && activeDocumentRuntime.exportDocument("markdown"));
  useMenuShortcut("export-pdf", () => documentExportReady && activeDocumentRuntime.exportDocument("pdf"));
  useMenuShortcut("export-word", () => documentExportReady && activeDocumentRuntime.exportDocument("word"));
  const focused = useSidebarFocus(
    documentsSurfaceActive && documentsRuntime.activeDocumentTarget ? `${spaceId}:${requestedProjectId}:${documentsRuntime.activeDocumentId}` : null
  );
  const filesRuntime = useProjectFilesRuntime({
    shown: filesSurfaceActive,
    target: readyRuntime?.filesTarget ?? null,
    selectedFileId: filesSurfaceActive ? routeState.activeFileId : null,
    onSelectFile: filesSurfaceActive ? routeState.setActiveFileId : undefined
  });

  if (runtime.status === "loading") {
    return null;
  }

  if (runtime.status === "unavailable") {
    return <UnavailableShellState description={runtime.description} onRetry={runtime.retry} />;
  }

  return (
    <ProjectScreen
      documentsSurface={
        <ProjectDocumentsSurface
          focused={focused}
          editorSurface={
            documentsRuntime.activeDocumentTarget ? <ProjectDocumentSurface closed={runtime.runtime.isReadOnly} readOnly={runtime.runtime.canPublish !== true} runtime={activeDocumentRuntime} /> : null
          }
          readOnly={runtime.runtime.canPublish !== true}
          runtime={documentsRuntime}
        />
      }
      focused={focused}
      filesSurface={<ProjectFilesSurface closed={runtime.runtime.isReadOnly} readOnly={runtime.runtime.canPublish !== true} runtime={filesRuntime} />}
      runtime={runtime.runtime}
    />
  );
};

const selectedSharedItemForProjectRoute = (
  activeSurface: ReturnType<typeof useProjectRouteState>["activeSurface"],
  activeItemId: string | null
): SharedSurfaceSelectedItem | null => {
  if (!activeItemId) {
    return null;
  }

  switch (activeSurface) {
    case "calendar":
      return { id: activeItemId, kind: "event" };
    case "tasks":
      return { id: activeItemId, kind: "task" };
    case "reminders":
      return { id: activeItemId, kind: "reminder" };
    default:
      return null;
  }
};
