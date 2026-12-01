import { FACETS_BACKUP_COMMANDS } from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";
import type { FacetsBackupAdapter } from "./types";

export const createFacetsBackupAdapter = (
  ipc: FacetsIpcTransport,
): FacetsBackupAdapter => ({
  createCloud: () =>
    ipc.send(FACETS_BACKUP_COMMANDS.createCloud, undefined),
  queryCloudStatus: () =>
    ipc.send(FACETS_BACKUP_COMMANDS.queryCloudStatus, undefined),
  saveToNativeFile: () =>
    ipc.send(FACETS_BACKUP_COMMANDS.saveToNativeFile, undefined),
  restoreFromNativeFile: () =>
    ipc.send(FACETS_BACKUP_COMMANDS.restoreFromNativeFile, undefined),
  restoreFromCloud: (confirmedBackupGeneration) =>
    ipc.send(FACETS_BACKUP_COMMANDS.restoreFromCloud, {
      confirmedBackupGeneration,
    }),
});
