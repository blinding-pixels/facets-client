import { createFeedbackAdapter, type FeedbackAdapter } from "../../platform/feedback/adapter";
import { useMemo, type ReactNode } from "react";
import {
  createFacetsAccountAdapter,
  type FacetsAccountAdapter
} from "../../platform/account";
import {
  createAppRuntimeAdapter,
  type AppRuntimeAdapter
} from "../../platform/app-runtime";
import {
  createFacetsBackupAdapter,
  type FacetsBackupAdapter
} from "../../platform/backup";
import {
  PlatformContext,
  type PlatformContextValue
} from "../../platform/context";
import {
  createFacetsDocumentsAdapter,
  type FacetsDocumentsAdapter
} from "../../platform/documents/adapter";
import { createFacetsFilesAdapter, type FacetsFilesAdapter } from "../../platform/files";
import { createFacetsIpcClient } from "../../platform/ipc";
import {
  createSpacesReadModelAdapter,
  type SpacesReadModelAdapter
} from "../../platform/read-models";
import { createFacetsRuntimeAdapter, type FacetsRuntimeAdapter } from "../../platform/runtime";
import { createSearchAdapter, type SearchAdapter } from "../../platform/search";
import { createSharedSurfacesAdapter, type SharedSurfacesAdapter } from "../../platform/shared-surfaces";
import { createShellAdapter, type ShellAdapter } from "../../platform/shell";
import { createSpacesAdapter, type SpacesAdapter } from "../../platform/spaces";

export interface PlatformProviderProps {
  children: ReactNode;
  feedbackAdapter?: FeedbackAdapter;
  accountAdapter?: FacetsAccountAdapter;
  appRuntimeAdapter?: AppRuntimeAdapter;
  backupAdapter?: FacetsBackupAdapter;
  documentsAdapter?: FacetsDocumentsAdapter;
  filesAdapter?: FacetsFilesAdapter;
  runtimeAdapter?: FacetsRuntimeAdapter;
  searchAdapter?: SearchAdapter;
  sharedSurfacesAdapter?: SharedSurfacesAdapter;
  shellAdapter?: ShellAdapter;
  spacesAdapter?: SpacesAdapter;
  spacesReadModelAdapter?: SpacesReadModelAdapter;
}

export const PlatformProvider = ({
  children,
  feedbackAdapter,
  accountAdapter,
  appRuntimeAdapter,
  backupAdapter,
  documentsAdapter,
  filesAdapter,
  runtimeAdapter,
  searchAdapter,
  sharedSurfacesAdapter,
  shellAdapter,
  spacesAdapter,
  spacesReadModelAdapter
}: PlatformProviderProps) => {
  const ipc = useMemo(() => createFacetsIpcClient(), []);
  const value = useMemo<PlatformContextValue>(
    () => ({
      feedbackAdapter: feedbackAdapter ?? createFeedbackAdapter(ipc),
      accountAdapter: accountAdapter ?? createFacetsAccountAdapter(ipc),
      appRuntimeAdapter: appRuntimeAdapter ?? createAppRuntimeAdapter(ipc),
      backupAdapter: backupAdapter ?? createFacetsBackupAdapter(ipc),
      documentsAdapter: documentsAdapter ?? createFacetsDocumentsAdapter(ipc),
      filesAdapter: filesAdapter ?? createFacetsFilesAdapter(ipc),
      runtimeAdapter: runtimeAdapter ?? createFacetsRuntimeAdapter(ipc),
      searchAdapter: searchAdapter ?? createSearchAdapter(ipc),
      sharedSurfacesAdapter: sharedSurfacesAdapter ?? createSharedSurfacesAdapter(ipc),
      shellAdapter: shellAdapter ?? createShellAdapter(ipc),
      spacesAdapter: spacesAdapter ?? createSpacesAdapter(ipc),
      spacesReadModelAdapter: spacesReadModelAdapter ?? createSpacesReadModelAdapter(ipc)
    }),
    [
      feedbackAdapter,      accountAdapter,
      appRuntimeAdapter,
      backupAdapter,
      documentsAdapter,
      filesAdapter,
      ipc,
      runtimeAdapter,
      searchAdapter,
      sharedSurfacesAdapter,
      shellAdapter,
      spacesAdapter,
      spacesReadModelAdapter
    ]
  );

  return <PlatformContext.Provider value={value}>{children}</PlatformContext.Provider>;
};
