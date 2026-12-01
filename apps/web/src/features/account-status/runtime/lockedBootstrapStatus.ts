import type { LockedAccountBootstrapStatusDto } from "@facets/contracts";

export type LockedBootstrapStatus = LockedAccountBootstrapStatusDto;

export const lockedBootstrapQueryKeys = {
  all: ["locked-bootstrap"] as const,
  status: ["locked-bootstrap", "account-status"] as const,
} as const;

export const isLockedBootstrapQueryKey = (
  queryKey: readonly unknown[],
): boolean => queryKey[0] === lockedBootstrapQueryKeys.all[0];
