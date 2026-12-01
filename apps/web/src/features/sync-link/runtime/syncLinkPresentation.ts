import type { SyncLinkUnavailableReasonDto } from "@facets/contracts";
import { syncLinkFailure } from "../../../platform/failures";

export const formatSyncLinkUnavailableReason = (reason?: SyncLinkUnavailableReasonDto | null): string =>
  syncLinkFailure(reason).words;
