import type { IsoTimestamp } from "./common";

export const RECOVERY_PHRASE_CONFIRMATION_STATES = [
  "not-started",
  "phrase-generated",
  "phrase-revealed",
  "confirmation-required",
  "confirmed",
  "failed",
] as const;

export type RecoveryPhraseConfirmationStateDto =
  (typeof RECOVERY_PHRASE_CONFIRMATION_STATES)[number];

export type {
  RecoveryPhraseConfirmationStatusDto,
  RecoveryPhraseFlowResultDto,
  RecoveryPhraseFlowStatusDto,
  RecoveryPhraseWordSlotDto,
} from "../generated/account-sync-link";

export const RECOVERY_RESTORE_STATES = [
  "restore-ready",
  "restore-in-progress",
  "restore-confirmed",
  "restore-failed",
  "restore-unavailable",
  "restore-relink-required",
] as const;

export type RecoveryRestoreStateDto =
  (typeof RECOVERY_RESTORE_STATES)[number];

export const RECOVERY_RESTORE_FAILURE_REASONS = [
  "recovery-phrase-invalid",
  "recovery-phrase-incomplete",
  "recovery-phrase-rate-limited",
  "restore-main-store-missing",
  "restore-store-unavailable",
  "restore-native-unavailable",
  "restore-unlock-key-unavailable",
  "restore-vault-authority-invalid",
  "restore-dismissed",
  "restore-provider-unavailable",
  "restore-account-link-required",
] as const;

export type RecoveryRestoreFailureReasonDto =
  (typeof RECOVERY_RESTORE_FAILURE_REASONS)[number];

export interface RecoveryRestoreStatusDto {
  state: RecoveryRestoreStateDto;
  failureReason: RecoveryRestoreFailureReasonDto | null;
  verifiedAt: IsoTimestamp | null;
}
