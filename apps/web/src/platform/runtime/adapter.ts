import { FACETS_RUNTIME_COMMANDS, FACETS_SHELL_EVENTS } from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";
import type {
  BackendCommandDto,
  BackendStatusDto,
  FacetsRuntimeAdapter,
  RuntimeStatus,
  RuntimeStatusEventDto
} from "./types";

export const mapBackendStatusDto = (status: BackendStatusDto): RuntimeStatus => ({
  state: status.state,
  locked: status.state === "locked",
  workspaceGrantRevoked: status.state === "paused",
  workspaceGranted: ["workspace-granted", "local-store-open", "sync-enrolled", "runtime-material-ready"].includes(status.state),
  localStoreOpen: ["local-store-open", "sync-enrolled", "runtime-material-ready"].includes(status.state),
  localStore: status.localStore,
  sync: status.sync,
  unsupportedReason: status.unsupportedReason,
  authorityGeneration: status.authorityGeneration
});

export const createFacetsRuntimeAdapter = (ipc: FacetsIpcTransport): FacetsRuntimeAdapter => ({
  getBackendStatus: async () => mapBackendStatusDto(await ipc.send(FACETS_RUNTIME_COMMANDS.backendStatus, undefined)),
  getRelayStatus: () => ipc.send(FACETS_RUNTIME_COMMANDS.relayStatus, undefined),
  getSyncActivity: () => ipc.send(FACETS_RUNTIME_COMMANDS.syncActivity, undefined),
  getDiagnosticsStatus: () => ipc.send(FACETS_RUNTIME_COMMANDS.diagnosticsStatus, undefined),
  getBackgroundStatus: () => ipc.send(FACETS_RUNTIME_COMMANDS.backgroundStatus, undefined),
  subscribeBackgroundStatus: async (handler) => ipc.subscribe ? ipc.subscribe(FACETS_SHELL_EVENTS.backgroundStatus, handler) : () => undefined,
  subscribeRuntimeStatus: async (handler) => subscribeRuntimeStatus(ipc, handler),
  subscribeFlushPendingSaves: async (handler) =>
    ipc.subscribe ? ipc.subscribe(FACETS_SHELL_EVENTS.flushPendingSaves, handler) : () => undefined,
  confirmPendingSavesFlushed: async (requestId) => {
    await ipc.send(FACETS_RUNTIME_COMMANDS.windowPendingSavesFlushed, { requestId });
  },
  unlock: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultUnlock),
  recoverBootstrap: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultRecoverBootstrap),
  linkThisDevice: () => ipc.send(FACETS_RUNTIME_COMMANDS.vaultLinkThisDevice, undefined),
  setAside: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultSetAside),
  startOver: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultStartOver),
  moveHere: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultMoveHere),
  lock: () => invokeCommand(ipc, FACETS_RUNTIME_COMMANDS.vaultLock)
});

const invokeCommand = (
  ipc: FacetsIpcTransport,
  command:
    | typeof FACETS_RUNTIME_COMMANDS.vaultUnlock
    | typeof FACETS_RUNTIME_COMMANDS.vaultRecoverBootstrap
    | typeof FACETS_RUNTIME_COMMANDS.vaultSetAside
    | typeof FACETS_RUNTIME_COMMANDS.vaultStartOver
    | typeof FACETS_RUNTIME_COMMANDS.vaultMoveHere
    | typeof FACETS_RUNTIME_COMMANDS.vaultLock
): Promise<BackendCommandDto> => ipc.send(command, undefined);

const subscribeRuntimeStatus = async (
  ipc: FacetsIpcTransport,
  handler: (event: RuntimeStatusEventDto) => void
): Promise<() => void> => {
  if (!ipc.subscribe) {
    return () => undefined;
  }

  return ipc.subscribe(FACETS_SHELL_EVENTS.runtimeStatus, handler);
};
