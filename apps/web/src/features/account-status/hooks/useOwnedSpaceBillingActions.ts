import { useCallback, useState } from "react";
import type { SpacesReadModelSpaceDto } from "@facets/contracts";
import { usePlatformAdapter } from "../../../platform/context";
import type { SpacesAdapter } from "../../../platform/spaces";
import { spaceBillingOpenFailure, unreasonedFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";

interface UseOwnedSpaceBillingActionsOptions {
  onLinkAccount: () => void;
  spacesAdapter?: SpacesAdapter;
}

export interface OwnedSpaceBillingActions {
  openingSpaceId: string | null;
  statusMessage: string | null;
  openBilling: (space: SpacesReadModelSpaceDto) => Promise<void>;
}

export const useOwnedSpaceBillingActions = ({
  onLinkAccount,
  spacesAdapter: providedSpacesAdapter,
}: UseOwnedSpaceBillingActionsOptions): OwnedSpaceBillingActions => {
  const spacesAdapter = usePlatformAdapter("spacesAdapter", providedSpacesAdapter);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [openingSpaceId, setOpeningSpaceId] = useState<string | null>(null);

  const report = useFailureReport();

  const openBilling = useCallback(
    async (space: SpacesReadModelSpaceDto): Promise<void> => {
      setOpeningSpaceId(space.spaceId);
      setStatusMessage(null);
      try {
        const response = await spacesAdapter.openPaidBilling({ spaceId: space.spaceId });
        if (response.status === "opened") {
          setStatusMessage(`${space.name} billing opened in your browser.`);
          return;
        }
        setStatusMessage(
          report(
            response.unavailableReason
              ? spaceBillingOpenFailure(response.unavailableReason)
              : unreasonedFailure("Space billing is unavailable."),
            {
              retry: { label: "Try again", run: () => void openBilling(space) },
              "link-account": { label: "Link account", run: onLinkAccount },
            },
          ),
        );
      } catch {
        setStatusMessage(report(unreasonedFailure("Space billing is unavailable."), { retry: { label: "Try again", run: () => void openBilling(space) } }));
      } finally {
        setOpeningSpaceId(null);
      }
    },
    [onLinkAccount, report, spacesAdapter],
  );

  return {
    openingSpaceId,
    statusMessage,
    openBilling,
  };
};
