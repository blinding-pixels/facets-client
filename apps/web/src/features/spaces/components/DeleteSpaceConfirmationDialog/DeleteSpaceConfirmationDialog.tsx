import { isSpaceForgetTarget, isSpaceCleanupInProgress } from "../../runtime/useSpaceDeleteMenu";
import { useId, useRef } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import { devicePlatform } from "../../../../platform/shell";
import type {
  SpaceBillingFreezeReasonDto,
  SpaceBillingStateDto,
} from "@facets/contracts";
import { BusyButton } from "../../../../ui/BusyButton";

export interface DeleteSpaceConfirmationTarget {
  id: string;
  name: string;
  membershipStatus?: string;
  cloudCleanupStatus?: "in-progress" | "done" | "needs-attention";
  billingFreezeReason?: SpaceBillingFreezeReasonDto | null;
  billingState?: SpaceBillingStateDto;
  canManageBilling?: boolean;
}

interface DeleteSpaceConfirmationDialogProps {
  billingStatusMessage?: string | null;
  isDeleting: boolean;
  isOpeningBilling?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
  onManageBilling?: () => void;
  target: DeleteSpaceConfirmationTarget;
}

export const DeleteSpaceConfirmationDialog = ({
  billingStatusMessage = null,
  isDeleting,
  isOpeningBilling = false,
  onCancel,
  onConfirm,
  onManageBilling,
  target
}: DeleteSpaceConfirmationDialogProps) => {
  const closed = target.membershipStatus === "closed";
  const forget = isSpaceForgetTarget(target);
  const cleanupInProgress = isSpaceCleanupInProgress(target);
  const confirmDisabled = isDeleting || isOpeningBilling || cleanupInProgress;
  const headingId = useId();
  const descriptionId = useId();
  const billingInfoId = useId();
  const billingStatusId = useId();
  const progressStatusId = useId();
  const cancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const progressMessage = cleanupInProgress ? "Cloud cleanup is in progress. This Space can be removed when cleanup finishes." : isDeleting ? `${closed ? "Removing" : forget ? "Forgetting" : "Deleting"} ${target.name}.` : "";
  const showBillingInfo = Boolean(!forget && (target.canManageBilling || target.billingState === "frozen"));
  const showManageBilling = Boolean(!forget && target.canManageBilling && onManageBilling);
  const descriptionIds = [
    descriptionId,
    showBillingInfo ? billingInfoId : null,
    billingStatusId,
    progressStatusId
  ].filter(Boolean).join(" ");

  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionIds}
      busy={isDeleting || isOpeningBilling}
      initialFocusRef={cancelButtonRef}
      canDismiss={!isDeleting && !isOpeningBilling}
      onDismiss={onCancel}
      tone="danger"
    >
        <header className="grid gap-2xs">
          <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
            {closed ? "Remove from this device" : forget ? "Forget this Space?" : `Delete ${target.name}?`}
          </h2>
          <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
            {closed ? "This Space was closed by its owner. Removing it deletes the local copy from this device only." : forget ? "You no longer have access. This removes the local copy from this device. It does not affect other members." : `This permanently closes this Space for everyone and ends all member access. Confirm with ${devicePlatform.unlockMethod}. Cloud files are deleted asynchronously after closure. The Closed Space stays on this device until you remove it. This cannot be undone.`}
          </p>
          {showBillingInfo ? (
            <p id={billingInfoId} className="m-0 text-body-sm text-text-secondary">
              Deleting a Space does not cancel billing. Cancelling billing does not delete this Space.
            </p>
          ) : null}
        </header>

        <div className="min-h-5 text-label-sm text-text-secondary">
          <p id={billingStatusId} role="status" aria-live="polite" aria-atomic="true" className="m-0">
            {billingStatusMessage ?? ""}
          </p>
          <p id={progressStatusId} role="status" aria-live="polite" aria-atomic="true" className="m-0">
            {progressMessage}
          </p>
        </div>

        <div className="flex flex-wrap justify-end gap-xs">
          {showManageBilling ? (
            <BusyButton
              type="button"
              busy={isDeleting || isOpeningBilling}
              onClick={onManageBilling}
              className="rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            >
              {isOpeningBilling ? "Opening billing" : "Manage Space billing"}
            </BusyButton>
          ) : null}
          <button
            ref={cancelButtonRef}
            type="button"
            disabled={isDeleting || isOpeningBilling}
            onClick={onCancel}
            className="rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text-secondary hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          >
            Cancel
          </button>
          <BusyButton
            type="button"
            busy={confirmDisabled}
            onClick={onConfirm}
            className="rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) aria-disabled:cursor-not-allowed aria-disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          >
            {closed ? (isDeleting ? "Removing" : "Remove from this device") : forget ? (isDeleting ? "Forgetting" : "Forget Space") : (isDeleting ? "Deleting" : "Delete Space")}
          </BusyButton>
        </div>
    </ModalDialog>
  );
};
