import type {
  AccountDeviceMutationResultDto,
  BackendCommandDto,
  BackendStateDto,
  BackendStatusDto,
  BackgroundStatusDto,
  LocalStoreStatusDto,
  RelayReadinessDto,
  SyncActivityDto,
  SyncStatusDto,
} from "@facets/contracts";
import type { DiagnosticsStatusDto } from "@facets/contracts/generated/command-registry";

export type {
  BackendCommandDto,
  BackendCommandStatusDto,
  BackendEngineDto,
  BackendStateDto,
  BackendStatusDto,
  BackgroundContinuityStateDto,
  BackgroundKernelModeDto,
  BackgroundServicesStatusDto,
  BackgroundStatusDto,
  HostMaterialStateDto,
  LocalReminderStateDto,
  LocalStoreStateDto,
  LocalStoreStatusDto,
  RelayReadinessDto,
  RelayReadinessStateDto,
  SyncActivityDto,
  SyncActivityItemDto,
  SyncServicePhaseDto,
  SyncStateDto,
  SyncStatusDto,
  SyncWaitDto,
  UnsentWorkCountsDto,
  UpdateDeadlineDto,
} from "@facets/contracts";
export type { DiagnosticsStatusDto } from "@facets/contracts/generated/command-registry";

export interface RuntimeStatusEventDto {
  backend: BackendStatusDto;
  background: BackgroundStatusDto;
}

export interface RuntimeStatus {
  state: BackendStateDto;
  locked: boolean;
  workspaceGrantRevoked: boolean;
  workspaceGranted: boolean;
  localStoreOpen: boolean;
  localStore: LocalStoreStatusDto;
  sync: SyncStatusDto;
  unsupportedReason: string | null;
  authorityGeneration: number;
}

export interface FacetsRuntimeAdapter {
  getBackendStatus: () => Promise<RuntimeStatus>;
  getRelayStatus: () => Promise<RelayReadinessDto>;
  getSyncActivity: () => Promise<SyncActivityDto>;
  getDiagnosticsStatus: () => Promise<DiagnosticsStatusDto>;
  getBackgroundStatus: () => Promise<BackgroundStatusDto>;
  subscribeBackgroundStatus: (handler: (status: BackgroundStatusDto) => void) => Promise<() => void>;
  subscribeRuntimeStatus: (handler: (event: RuntimeStatusEventDto) => void) => Promise<() => void>;
  subscribeFlushPendingSaves: (handler: (requestId: number) => void) => Promise<() => void>;
  confirmPendingSavesFlushed: (requestId: number) => Promise<void>;
  unlock: () => Promise<BackendCommandDto>;
  recoverBootstrap: () => Promise<BackendCommandDto>;
  linkThisDevice?: () => Promise<AccountDeviceMutationResultDto>;
  setAside: () => Promise<BackendCommandDto>;
  startOver: () => Promise<BackendCommandDto>;
  moveHere: () => Promise<BackendCommandDto>;
  lock: () => Promise<BackendCommandDto>;
}
