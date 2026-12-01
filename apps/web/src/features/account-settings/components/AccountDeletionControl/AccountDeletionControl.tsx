import type { AccountDeletionConfirmationDto, AccountDeletionStateDto } from "@facets/contracts";
import { useState } from "react";
import {
  accountDeletionBillingCopy,
  accountDeletionStatusCopy,
  accountDeletionStillBillingLine,
  accountSettingCopy,
} from "../../runtime/accountSettingsCopy";
import { useDeleteAccount, useOpenAccountBilling } from "../../runtime/useAccountSettings";
import { AccountDeletionBlockers } from "./AccountDeletionBlockers";
import { AccountDeletionConfirmDialog } from "./AccountDeletionConfirmDialog";
import type { AccountDeletionSpaceActions } from "./AccountDeletionSpaceActions";

interface AccountDeletionControlProps {
  labelId: string;
  value: AccountDeletionStateDto;
  spaceActions: AccountDeletionSpaceActions;
}

export const AccountDeletionControl = ({ labelId, value, spaceActions }: AccountDeletionControlProps) => {
  const deletion = useDeleteAccount();
  const billing = useOpenAccountBilling();
  const [confirming, setConfirming] = useState(false);
  const stillBillingLine = accountDeletionStillBillingLine(value.stillBilling);
  const billingMessage = billing.isSuccess
    ? billing.data.status === "opened"
      ? accountDeletionBillingCopy.opened
      : accountDeletionBillingCopy.failed
    : billing.isError
      ? accountDeletionBillingCopy.failed
      : null;
  const status = accountDeletionStatusCopy[value.status];
  const showBlockers =
    (value.status === "blocked" && value.blockingSpaces.length > 0) || value.status === "relay-refused";

  const confirm = (confirmWith: AccountDeletionConfirmationDto) =>
    deletion.mutate(confirmWith, { onSuccess: () => setConfirming(false) });

  return (
    <div className="grid w-full max-w-2xl gap-xs">
      {status ? (
        <p className="m-0 text-label-sm text-text-secondary" role="status" aria-live="polite">
          {status}
        </p>
      ) : null}
      {showBlockers ? (
        <AccountDeletionBlockers
          blockingSpaces={value.blockingSpaces}
          unseenSharedSpace={value.status === "relay-refused"}
          spaceActions={spaceActions}
        />
      ) : null}
      {deletion.error && !confirming ? (
        <p className="m-0 text-label-sm text-danger" role="alert">
          {deletion.error.message}
        </p>
      ) : null}
      {value.status === "available" ? (
        <button
          type="button"
          aria-labelledby={labelId}
          aria-haspopup="dialog"
          onClick={() => {
            deletion.reset();
            billing.reset();
            setConfirming(true);
          }}
          className="justify-self-start rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          {accountSettingCopy["delete-account"].label}
        </button>
      ) : null}
      {confirming ? (
        <AccountDeletionConfirmDialog
          error={deletion.error?.message ?? null}
          isDeleting={deletion.isPending}
          onCancel={() => setConfirming(false)}
          onConfirm={confirm}
          stillBillingLine={stillBillingLine}
          billingMessage={billingMessage}
          isOpeningBilling={billing.isPending}
          onManageBilling={() => billing.mutate()}
        />
      ) : null}
    </div>
  );
};
