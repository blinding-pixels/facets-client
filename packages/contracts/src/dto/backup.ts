export type {
  DataBackupCloudCreateResponseDto,
  DataBackupCloudCreateStateDto,
  DataBackupCloudStateDto,
  DataBackupCloudStatusDto,
  DataBackupLocalFileResponseDto,
  DataBackupLocalFileStatusDto,
  DataBackupRestoreResponseDto,
  DataBackupRestoreStatusDto,
} from "../generated/command-registry";

export const FACETS_BACKUP_COMMANDS = {
  createCloud: "facets_backup_create_cloud",
  queryCloudStatus: "facets_backup_query_cloud_status",
  restoreFromCloud: "facets_backup_restore_from_cloud",
  restoreFromNativeFile: "facets_backup_restore_from_native_file",
  saveToNativeFile: "facets_backup_save_to_native_file",
} as const;
