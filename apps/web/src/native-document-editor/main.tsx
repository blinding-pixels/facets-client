import { useQueryClient } from "@tanstack/react-query";
import React, { useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import "@facets/ui/styles.css";
import { RootErrorBoundary } from "../app/bootstrap/RootErrorBoundary";
import { FacetsQueryProvider } from "../app/providers/query";
import { RuntimeStatusProvider } from "../app/providers/RuntimeStatusProvider";
import { documentsQueryKeys, ProjectDocumentSurface, useProjectDocumentRuntime, type DocumentFileFormat, type DocumentFormattingCommandId, type ProjectDocumentSurfaceTarget } from "../features/documents";
import { createFacetsAccountAdapter } from "../platform/account";
import { createAppRuntimeAdapter } from "../platform/app-runtime";
import { PlatformContext, type PlatformContextValue } from "../platform/context";
import { createFacetsDocumentsAdapter } from "../platform/documents/adapter";
import { createFacetsFilesAdapter } from "../platform/files";
import { createFacetsIpcClient } from "../platform/ipc";
import { reportRuntimeError } from "../platform/observability";
import { createSpacesReadModelAdapter } from "../platform/read-models";
import { createFacetsRuntimeAdapter } from "../platform/runtime";
import { createSearchAdapter } from "../platform/search";
import { createSharedSurfacesAdapter } from "../platform/shared-surfaces";
import { createShellAdapter } from "../platform/shell";
import { createSpacesAdapter } from "../platform/spaces";
import { ErrorSlipProvider } from "../ui/error-slip";
import { LiveAnnouncerProvider } from "../ui/LiveAnnouncer";
import { createNativeIpcTransport, requestNativeDocument } from "./nativeTransport";
import { useHostChanges } from "./useHostChanges";

interface NativeDocumentAuthority {
  acceptedEpoch: number;
  grantEpoch: number;
  closed: boolean;
  readOnly: boolean;
}

interface NativeDocumentBoot extends NativeDocumentAuthority {
  spaceId: string;
  sourceProjectId: string;
  documentId: string;
  heading: string;
  projectName: string;
  parentSpaceName: string;
  newDocument: boolean;
}

declare global {
  interface Window {
    __facetsDocument?: (document: NativeDocumentBoot | null) => void;
    __facetsDocumentAuthority?: (authority: NativeDocumentAuthority) => void;
    __facetsFormatting?: (command: DocumentFormattingCommandId | "palette" | "comment") => void;
    __facetsExport?: (format: DocumentFileFormat) => void;
  }
}

const ipc = createFacetsIpcClient(createNativeIpcTransport());
const platform: PlatformContextValue = {
  accountAdapter: createFacetsAccountAdapter(ipc),
  appRuntimeAdapter: createAppRuntimeAdapter(ipc),
  documentsAdapter: createFacetsDocumentsAdapter(ipc, { pastesFromPage: true }),
  filesAdapter: createFacetsFilesAdapter(ipc),
  runtimeAdapter: createFacetsRuntimeAdapter(ipc),
  searchAdapter: createSearchAdapter(ipc),
  sharedSurfacesAdapter: createSharedSurfacesAdapter(ipc),
  shellAdapter: createShellAdapter(ipc),
  spacesAdapter: createSpacesAdapter(ipc),
  spacesReadModelAdapter: createSpacesReadModelAdapter(ipc)
};
const useNativeDocument = (): NativeDocumentBoot | null => {
  const queryClient = useQueryClient();
  const [boot, setBoot] = useState<NativeDocumentBoot | null>(null);
  useEffect(() => {
    window.__facetsDocument = setBoot;
    window.__facetsDocumentAuthority = (authority) => setBoot((current) => current && { ...current, ...authority });
    void requestNativeDocument().then((document) => setBoot(document as NativeDocumentBoot | null));
    return () => {
      delete window.__facetsDocument;
      delete window.__facetsDocumentAuthority;
    };
  }, []);
  useEffect(() => () => queryClient.removeQueries({ queryKey: documentsQueryKeys.all }), [boot?.documentId, queryClient]);
  return boot;
};

const NativeDocumentEditor = () => {
  const boot = useNativeDocument();
  const host = useHostChanges(boot?.spaceId ?? null);
  const target = useMemo<ProjectDocumentSurfaceTarget | null>(() => boot && {
    workspaceId: boot.spaceId,
    scope: {
      spaceId: boot.spaceId,
      sourceProjectId: boot.sourceProjectId,
      documentId: boot.documentId,
      acceptedEpoch: boot.acceptedEpoch,
      grantEpoch: boot.grantEpoch
    },
    heading: boot.heading,
    projectName: boot.projectName,
    parentSpaceName: boot.parentSpaceName,
    ...(boot.newDocument ? { initialContentState: "host-confirmed-new-empty" as const } : {})
  }, [boot]);
  const runtime = useProjectDocumentRuntime({
    target,
    shown: true,
    readOnly: boot?.readOnly ?? true,
    hostGeneration: host.generation,
    hostRetractedAt: host.retractedAt
  });
  const [paletteOpen, setPaletteOpen] = useState(false);
  useEffect(() => {
    window.__facetsFormatting = (command) =>
      command === "palette" ? setPaletteOpen((open) => !open) : command === "comment" ? runtime.openCommentComposer() : runtime.runFormattingCommand(command);
    window.__facetsExport = (format) => {
      if (runtime.status === "ready" && !(boot?.closed ?? true)) runtime.exportDocument(format);
    };
    return () => {
      delete window.__facetsFormatting;
      delete window.__facetsExport;
    };
  });
  return (
    <main className="min-h-screen bg-bg p-md font-sans text-text">
      <ProjectDocumentSurface closed={boot?.closed ?? true} palette={{ open: paletteOpen, setOpen: setPaletteOpen }} readOnly={boot?.readOnly ?? true} runtime={runtime} />
    </main>
  );
};

createRoot(document.getElementById("root") as HTMLElement, {
  onCaughtError: (error) => reportRuntimeError("react-caught-render", error),
  onUncaughtError: (error) => reportRuntimeError("react-uncaught-render", error),
  onRecoverableError: (error) => reportRuntimeError("react-recoverable-render", error)
}).render(
  <React.StrictMode>
    <PlatformContext.Provider value={platform}>
      <FacetsQueryProvider>
        <RootErrorBoundary>
          <RuntimeStatusProvider waitForEverySave>
            <LiveAnnouncerProvider>
              <ErrorSlipProvider>
                <NativeDocumentEditor />
              </ErrorSlipProvider>
            </LiveAnnouncerProvider>
          </RuntimeStatusProvider>
        </RootErrorBoundary>
      </FacetsQueryProvider>
    </PlatformContext.Provider>
  </React.StrictMode>
);
