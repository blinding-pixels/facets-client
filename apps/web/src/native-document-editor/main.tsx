import React, { useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import "@facets/ui/styles.css";
import { RootErrorBoundary } from "../app/bootstrap/RootErrorBoundary";
import { FacetsQueryProvider } from "../app/providers/query";
import { RuntimeStatusProvider } from "../app/providers/RuntimeStatusProvider";
import { ProjectDocumentSurface, useProjectDocumentRuntime, type ProjectDocumentSurfaceTarget } from "../features/documents";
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
import { createNativeIpcTransport } from "./nativeTransport";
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
    __facetsDocument?: NativeDocumentBoot;
    __facetsDocumentAuthority?: (authority: NativeDocumentAuthority) => void;
  }
}

const boot = window.__facetsDocument ?? null;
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
const useAuthority = (): NativeDocumentAuthority | null => {
  const [authority, setAuthority] = useState<NativeDocumentAuthority | null>(boot);
  useEffect(() => {
    window.__facetsDocumentAuthority = setAuthority;
    return () => {
      delete window.__facetsDocumentAuthority;
    };
  }, []);
  return authority;
};

const NativeDocumentEditor = () => {
  const host = useHostChanges(boot?.spaceId ?? null);
  const authority = useAuthority();
  const target = useMemo<ProjectDocumentSurfaceTarget | null>(() => boot && authority && {
    workspaceId: boot.spaceId,
    scope: {
      spaceId: boot.spaceId,
      sourceProjectId: boot.sourceProjectId,
      documentId: boot.documentId,
      acceptedEpoch: authority.acceptedEpoch,
      grantEpoch: authority.grantEpoch
    },
    heading: boot.heading,
    projectName: boot.projectName,
    parentSpaceName: boot.parentSpaceName,
    ...(boot.newDocument ? { initialContentState: "host-confirmed-new-empty" as const } : {})
  }, [authority]);
  const runtime = useProjectDocumentRuntime({
    target,
    shown: true,
    readOnly: authority?.readOnly ?? true,
    hostGeneration: host.generation,
    hostRetractedAt: host.retractedAt
  });
  return (
    <main className="min-h-screen bg-bg p-md font-sans text-text">
      <ProjectDocumentSurface closed={authority?.closed ?? true} readOnly={authority?.readOnly ?? true} runtime={runtime} />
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
