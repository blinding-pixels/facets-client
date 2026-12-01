import type { AccountDeletionBlockingSpaceDto } from "@facets/contracts";
import { useId } from "react";
import {
  accountDeletionAskOwnerCopy,
  accountDeletionBlockersHeadingCopy,
  accountDeletionBlockingSpaceReasonCopy,
  accountDeletionDeleteSpaceActionCopy,
  accountDeletionUnnamedSpaceCopy,
  accountDeletionUnseenSharedSpaceCopy,
} from "../../runtime/accountSettingsCopy";
import type { AccountDeletionSpaceActions } from "./AccountDeletionSpaceActions";

interface AccountDeletionBlockersProps {
  blockingSpaces: readonly AccountDeletionBlockingSpaceDto[];
  unseenSharedSpace: boolean;
  spaceActions: AccountDeletionSpaceActions;
}

export const AccountDeletionBlockers = ({
  blockingSpaces,
  unseenSharedSpace,
  spaceActions,
}: AccountDeletionBlockersProps) => {
  const headingId = useId();
  return (
    <section className="grid gap-xs" aria-labelledby={headingId}>
      <p id={headingId} className="m-0 text-label-sm font-semibold text-text">
        {accountDeletionBlockersHeadingCopy}
      </p>
      <ul className="m-0 grid list-none gap-xs p-0" aria-live="polite" aria-relevant="additions removals">
        {blockingSpaces.map((space) => (
          <AccountDeletionBlockingSpaceRow
            key={space.spaceId}
            blocking={space}
            spaceActions={spaceActions}
          />
        ))}
        {unseenSharedSpace ? (
          <li className="rounded-control border border-border-muted bg-surface px-sm py-xs text-label-sm text-text">
            {accountDeletionUnseenSharedSpaceCopy}
          </li>
        ) : null}
      </ul>
    </section>
  );
};

const AccountDeletionBlockingSpaceRow = ({
  blocking,
  spaceActions,
}: {
  blocking: AccountDeletionBlockingSpaceDto;
  spaceActions: AccountDeletionSpaceActions;
}) => {
  const nameId = useId();
  const name = blocking.name.trim() === "" ? accountDeletionUnnamedSpaceCopy : blocking.name;
  const shellSpace = spaceActions.spaces.find((space) => space.id === blocking.spaceId);
  const onDeleteSpace = spaceActions.onDeleteSpace;
  return (
    <li className="grid gap-3xs rounded-control border border-border-muted bg-surface px-sm py-xs sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center">
      <div className="grid gap-3xs">
        <span id={nameId} className="text-body-sm font-semibold text-text">
          {name}
        </span>
        <span className="text-label-sm text-text-secondary">
          {accountDeletionBlockingSpaceReasonCopy(blocking)}
          {blocking.role === "member" ? ` ${accountDeletionAskOwnerCopy}` : null}
        </span>
      </div>
      {blocking.role === "owner" && shellSpace && onDeleteSpace ? (
        <button
          type="button"
          aria-describedby={nameId}
          className="justify-self-start rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={(event) => onDeleteSpace(shellSpace, event.currentTarget)}
        >
          {accountDeletionDeleteSpaceActionCopy}
        </button>
      ) : null}
    </li>
  );
};
