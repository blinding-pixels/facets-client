import { useId } from "react";
import { FacetsIcon } from "../../../../ui/primitives/FacetsIcon";
import type { SpaceBillingStatusViewModel } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface SpaceBillingStatusPanelProps {
  billingStatus: SpaceBillingStatusViewModel;
}

export const SpaceBillingStatusPanel = ({ billingStatus }: SpaceBillingStatusPanelProps) => {
  const id = useId().replace(/:/g, "");
  const headingId = `space-billing-heading-${id}`;
  const statusId = `space-billing-status-${id}`;
  const isFrozen = billingStatus.state === "frozen";
  const buttonLabel = "Manage Space billing";

  if (!isFrozen && !billingStatus.canManageBilling && !billingStatus.managementStatusMessage) {
    return null;
  }

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface-container p-md shadow-soft-subtle"
      aria-labelledby={headingId}
    >
      <div className="flex flex-wrap items-start justify-between gap-md">
        <div>
          <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
            Space billing
          </h2>
        </div>
        {isFrozen ? (
          <span className="rounded-full bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text-secondary">
            Frozen
          </span>
        ) : null}
      </div>

      {isFrozen ? (
        <div className="mt-sm grid gap-2xs">
          <p className="m-0 font-bold text-text">This Space is frozen.</p>
          <p className="m-0 text-label-sm text-text-secondary">
            {billingStatus.canManageBilling
              ? ownerFreezeCopy(billingStatus.freezeReason)
              : "You can still read everything. Ask the Space owner to update billing."}
          </p>
        </div>
      ) : null}

      <div className="mt-md flex flex-wrap items-center gap-sm">
        {billingStatus.canManageBilling ? (
          <BusyButton
            type="button"
            busy={billingStatus.isOpeningBilling}
            aria-describedby={statusId}
            className="button-primary aria-disabled:cursor-not-allowed aria-disabled:opacity-60"
            onClick={() => void billingStatus.onOpenBilling()}
          >
            <FacetsIcon name="spaces" />
            {billingStatus.isOpeningBilling ? "Opening billing" : buttonLabel}
          </BusyButton>
        ) : null}
        <p id={statusId} role="status" aria-live="polite" className="m-0 text-label-sm text-text-secondary">
          {billingStatus.managementStatusMessage ?? statusCopy(billingStatus)}
        </p>
      </div>
    </section>
  );
};

const ownerFreezeCopy = (reason: SpaceBillingStatusViewModel["freezeReason"]): string => {
  switch (reason) {
    case "seat-overage":
      return "Add seats or reduce members to unfreeze this Space.";
    case "storage-overage":
      return "Reduce storage or add paid seats to unfreeze this Space.";
    case "subscription-lapsed":
    case "entitlement-expired":
      return "Restore the subscription to unfreeze this Space.";
    case "entitlement-pending":
      return "Confirming payment. This Space unfreezes as soon as the payment confirms.";
    case "entitlement-unavailable":
    default:
      return "Add seats, reduce members, restore the subscription, or reduce storage to unfreeze this Space.";
  }
};

const statusCopy = (billingStatus: SpaceBillingStatusViewModel): string =>
  billingStatus.state === "frozen" && billingStatus.canManageBilling
    ? "You can still read everything."
    : "";
