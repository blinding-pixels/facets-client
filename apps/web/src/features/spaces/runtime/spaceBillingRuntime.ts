import { useCallback, useRef, useState } from "react";
import { requestAccountVerificationSurface } from "../../../platform/account";
import { spaceBillingOpenFailure, unreasonedFailure } from "../../../platform/failures";
import type { SpacesAdapter } from "../../../platform/spaces";
import { useFailureReport } from "../../../ui/error-slip";

interface UseSpaceBillingRuntimeOptions {
  spaceId: string;
  spacesAdapter: SpacesAdapter;
}

export interface SpaceBillingRuntime {
  isOpeningBilling: boolean;
  managementStatusMessage: string | null;
  openPaidBilling: () => Promise<"opened" | "unavailable">;
}

export const useSpaceBillingRuntime = ({
  spaceId,
  spacesAdapter
}: UseSpaceBillingRuntimeOptions): SpaceBillingRuntime => {
  const [managementStatusMessage, setManagementStatusMessage] = useState<string | null>(null);
  const [isOpeningBilling, setIsOpeningBilling] = useState(false);
  const openingBillingPromiseRef = useRef<Promise<"opened" | "unavailable"> | null>(null);
  const report = useFailureReport();

  const openPaidBilling = useCallback(async () => {
    if (openingBillingPromiseRef.current) {
      return openingBillingPromiseRef.current;
    }
    const opening = (async () => {
      setIsOpeningBilling(true);
      setManagementStatusMessage(null);
      try {
        const response = await spacesAdapter.openPaidBilling({ spaceId });
        if (response.status === "opened") {
          setManagementStatusMessage("Billing opened in your browser.");
          return response.status;
        }
        setManagementStatusMessage(
          report(
            response.unavailableReason
              ? spaceBillingOpenFailure(response.unavailableReason)
              : unreasonedFailure("Space billing is unavailable."),
            {
              retry: { label: "Try again", run: () => void openPaidBilling() },
              "link-account": { label: "Link account", run: requestAccountVerificationSurface },
            },
          ),
        );
        return response.status;
      } catch {
        setManagementStatusMessage(report(unreasonedFailure("Space billing is unavailable."), { retry: { label: "Try again", run: () => void openPaidBilling() } }));
        return "unavailable";
      } finally {
        openingBillingPromiseRef.current = null;
        setIsOpeningBilling(false);
      }
    })();
    openingBillingPromiseRef.current = opening;
    return opening;
  }, [report, spaceId, spacesAdapter]);

  return {
    isOpeningBilling,
    managementStatusMessage,
    openPaidBilling
  };
};
