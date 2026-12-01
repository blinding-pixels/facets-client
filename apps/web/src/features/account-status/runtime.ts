import type { AccountBootstrapStatusDto } from "@facets/contracts";

export interface DerivedAccountStatusView {
  detail: string | null;
  statusLabel: string | null;
}

export const deriveAccountStatusView = (
  status: AccountBootstrapStatusDto | null,
): DerivedAccountStatusView => {
  if (!status) {
    return {
      detail: "Account details aren't available right now.",
      statusLabel: "Unavailable",
    };
  }

  if (status.onboardingComplete) {
    return { detail: null, statusLabel: null };
  }

  return {
    detail: "Account setup isn't finished yet.",
    statusLabel: "Setup unfinished",
  };
};
