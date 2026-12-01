import type { AccountDeletionConfirmationDto } from "@facets/contracts";
import { useId, useRef } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import {
  accountDeletionBillingCopy,
  accountDeletionDialogCopy,
} from "../../runtime/accountSettingsCopy";
import { BusyButton } from "../../../../ui/BusyButton";

interface AccountDeletionConfirmDialogProps {
  error: string | null;
  isDeleting: boolean;
  onCancel: () => void;
  onConfirm: (confirmWith: AccountDeletionConfirmationDto) => void;
  stillBillingLine: string | null;
  billingMessage: string | null;
  isOpeningBilling: boolean;
  onManageBilling: () => void;
}

const dangerButtonClassName =
  "rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const AccountDeletionConfirmDialog = ({
  error,
  isDeleting,
  onCancel,
  onConfirm,
  stillBillingLine,
  billingMessage,
  isOpeningBilling,
  onManageBilling,
}: AccountDeletionConfirmDialogProps) => {
  const titleId = useId();
  const descriptionId = useId();
  const cancelRef = useRef<HTMLButtonElement | null>(null);
  return (
    <ModalDialog
      labelledBy={titleId}
      describedBy={descriptionId}
      initialFocusRef={cancelRef}
      onDismiss={onCancel}
      canDismiss={!isDeleting}
      busy={isDeleting}
      restoreFocusOnClose
      size="compact"
      tone="danger"
    >
      <h2 id={titleId} className="m-0 font-serif text-heading-3 tracking-heading">
        {accountDeletionDialogCopy.title}
      </h2>
      <div id={descriptionId} className="grid gap-xs">
        {stillBillingLine ? (
          <p className="m-0 text-body-sm font-bold text-text">{stillBillingLine}</p>
        ) : null}
        {accountDeletionDialogCopy.lines.map((line) => (
          <p key={line} className="m-0 text-body-sm text-text">
            {line}
          </p>
        ))}
      </div>
      {stillBillingLine ? (
        <BusyButton
          type="button"
          busy={isOpeningBilling}
          disabled={isDeleting || isOpeningBilling}
          onClick={onManageBilling}
          className="justify-self-start rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          {accountDeletionBillingCopy.manage}
        </BusyButton>
      ) : null}
      <p
        className={`m-0 text-label-sm text-text-secondary ${billingMessage ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {billingMessage ?? ""}
      </p>
      {error ? (
        <p className="m-0 text-label-sm text-danger" role="alert">
          {error}
        </p>
      ) : null}
      <p className="sr-only" role="status" aria-live="polite">
        {isDeleting ? accountDeletionDialogCopy.deleting : ""}
      </p>
      <div className="flex flex-wrap justify-end gap-xs">
        <button
          ref={cancelRef}
          type="button"
          disabled={isDeleting}
          onClick={onCancel}
          className="rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text-secondary hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          {accountDeletionDialogCopy.cancel}
        </button>
        <BusyButton
          type="button"
          busy={isDeleting}
          onClick={() => onConfirm("recovery-phrase")}
          className={dangerButtonClassName}
        >
          {accountDeletionDialogCopy.recoveryPhrase}
        </BusyButton>
        <BusyButton
          type="button"
          busy={isDeleting}
          onClick={() => onConfirm("touch-id")}
          className={dangerButtonClassName}
        >
          {accountDeletionDialogCopy.touchId}
        </BusyButton>
      </div>
    </ModalDialog>
  );
};
