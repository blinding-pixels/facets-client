import type {
  DataBackupCloudCreateResponseDto,
  DataBackupCloudStatusDto,
  DataBackupLocalFileResponseDto,
  DataBackupRestoreResponseDto,
} from "@facets/contracts";

export interface FacetsBackupAdapter {
  createCloud: () => Promise<DataBackupCloudCreateResponseDto>;
  queryCloudStatus: () => Promise<DataBackupCloudStatusDto>;
  saveToNativeFile: () => Promise<DataBackupLocalFileResponseDto>;
  restoreFromNativeFile: () => Promise<DataBackupRestoreResponseDto>;
  restoreFromCloud: (
    confirmedBackupGeneration: number,
  ) => Promise<DataBackupRestoreResponseDto>;
}

export type {
  DataBackupCloudCreateResponseDto,
  DataBackupCloudStatusDto,
  DataBackupLocalFileResponseDto,
  DataBackupRestoreResponseDto,
} from "@facets/contracts";
