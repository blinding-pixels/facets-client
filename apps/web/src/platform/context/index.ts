import type { FeedbackAdapter } from "../feedback/adapter";
import { createContext, useContext } from "react";
import type { FacetsAccountAdapter } from "../account";
import type { AppRuntimeAdapter } from "../app-runtime";
import type { FacetsBackupAdapter } from "../backup";
import type { FacetsDocumentsAdapter } from "../documents/adapter";
import type { FacetsFilesAdapter } from "../files";
import type { SpacesReadModelAdapter } from "../read-models";
import type { FacetsRuntimeAdapter } from "../runtime";
import type { SearchAdapter } from "../search";
import type { SharedSurfacesAdapter } from "../shared-surfaces";
import type { ShellAdapter } from "../shell";
import type { SpacesAdapter } from "../spaces";

export interface PlatformContextValue {
  feedbackAdapter?: FeedbackAdapter;
  accountAdapter: FacetsAccountAdapter;
  appRuntimeAdapter: AppRuntimeAdapter;
  backupAdapter?: FacetsBackupAdapter;
  documentsAdapter: FacetsDocumentsAdapter;
  filesAdapter: FacetsFilesAdapter;
  runtimeAdapter: FacetsRuntimeAdapter;
  searchAdapter: SearchAdapter;
  sharedSurfacesAdapter: SharedSurfacesAdapter;
  shellAdapter: ShellAdapter;
  spacesAdapter: SpacesAdapter;
  spacesReadModelAdapter: SpacesReadModelAdapter;
}

export const PlatformContext = createContext<PlatformContextValue | null>(null);

export const usePlatform = (): PlatformContextValue => {
  const context = useContext(PlatformContext);

  if (!context) {
    throw new Error("PlatformProvider is required.");
  }

  return context;
};

export const usePlatformAdapter = <Key extends keyof PlatformContextValue>(
  key: Key,
  provided?: PlatformContextValue[Key]
): PlatformContextValue[Key] => {
  const context = useContext(PlatformContext);
  const adapter = provided ?? context?.[key];

  if (!adapter) {
    throw new Error("PlatformProvider is required.");
  }

  return adapter;
};
