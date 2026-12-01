import { useId } from "react";
import type {
  SpaceBillingFreezeReasonDto,
  SpaceBillingManagementUnavailableReasonDto,
  SpacesReadModelBillingStatusDto,
  SpacesReadModelSpaceDto,
} from "@facets/contracts";
import { BusyButton } from "../../../../ui/BusyButton";

interface AccountOwnedSpacesSectionProps {
  openingSpaceId: string | null;
  spaces: SpacesReadModelSpaceDto[];
  statusMessage: string | null;
  onManageBilling: (space: SpacesReadModelSpaceDto) => void;
}

export const AccountOwnedSpacesSection = ({
  openingSpaceId,
  spaces,
  statusMessage,
  onManageBilling,
}: AccountOwnedSpacesSectionProps) => {
  const headingId = useId();
  const statusId = useId();
  const ownerSpaces = spaces.filter((space) => space.membershipRole === "owner");

  if (ownerSpaces.length === 0) {
    return null;
  }

  return (
    <section className="grid gap-xs" aria-labelledby={headingId}>
      <h3 id={headingId} className="m-0 text-label-sm font-bold uppercase tracking-wide text-text-secondary">
        Spaces you own
      </h3>
      <div className="overflow-x-auto rounded-control border border-border-muted">
        <table className="w-full border-collapse text-left text-label-sm">
          <thead className="bg-surface-low text-text-secondary">
            <tr>
              <th scope="col" className="px-xs py-2xs font-medium">
                Space
              </th>
              <th scope="col" className="px-xs py-2xs font-medium">
                Billing state
              </th>
              <th scope="col" className="px-xs py-2xs font-medium">
                Action
              </th>
            </tr>
          </thead>
          <tbody>
            {ownerSpaces.map((space) => {
              const isOpening = openingSpaceId === space.spaceId;
              const canOpenBilling = space.billingStatus.canManageBilling;
              const managementUnavailableMessage = billingManagementUnavailableLabel(
                space.billingStatus.managementUnavailableReason,
              );
              return (
                <tr key={space.spaceId} className="border-t border-border-muted">
                  <th scope="row" className="max-w-[9rem] px-xs py-xs font-medium text-text">
                    <span className="block truncate">{space.name}</span>
                  </th>
                  <td className="px-xs py-xs text-text-secondary">
                    {billingStateLabel(space.billingStatus)}
                  </td>
                  <td className="px-xs py-xs">
                    {space.billingStatus.canManageBilling ? (
                      <BusyButton
                        type="button"
                        className="rounded-control border border-border-muted bg-surface px-xs py-2xs font-medium text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                        disabled={!canOpenBilling}
                        busy={openingSpaceId !== null}
                        aria-describedby={statusId}
                        onClick={() => onManageBilling(space)}
                      >
                        {isOpening ? "Opening" : "Manage Space billing"}
                      </BusyButton>
                    ) : (
                      <span className="text-text-secondary">{managementUnavailableMessage}</span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p
        id={statusId}
        className={`m-0 text-label-sm text-text-secondary ${statusMessage ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {statusMessage ?? ""}
      </p>
    </section>
  );
};

function billingStateLabel(status: SpacesReadModelBillingStatusDto): string {
  if (status.state === "frozen") {
    return `Frozen: ${freezeReasonLabel(status.freezeReason)}`;
  }
  return "Free / paid active";
}

function freezeReasonLabel(reason: SpaceBillingFreezeReasonDto | null): string {
  switch (reason) {
    case "seat-overage":
      return "seat overage";
    case "storage-overage":
      return "storage overage";
    case "subscription-lapsed":
      return "subscription lapsed";
    case "entitlement-expired":
      return "billing access expired";
    case "entitlement-pending":
      return "confirming payment";
    case "entitlement-unavailable":
    default:
      return "billing unavailable";
  }
}

function billingManagementUnavailableLabel(
  reason: SpaceBillingManagementUnavailableReasonDto | null,
): string {
  switch (reason) {
    case "account-link-required":
      return "Link your Facets account to manage billing.";
    case "owner-authority-required":
      return "Only the Space owner can manage billing.";
    case "space-billing-unavailable":
      return "Space billing unavailable.";
    case "billing-management-unavailable":
    default:
      return "Billing management unavailable.";
  }
}
