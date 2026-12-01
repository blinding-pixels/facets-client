import { useId } from "react";
import type { PendingInviteRowViewModel, ProcessingInviteRowViewModel } from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface PendingInviteRowProps {
  invite: PendingInviteRowViewModel;
  onAccept: (inviteId: string) => void;
}

interface ProcessingInviteRowProps {
  invite: ProcessingInviteRowViewModel;
}

export const PendingInviteRow = ({ invite, onAccept }: PendingInviteRowProps) => {
  const rejoinNoticeId = useId();
  return (
    <li className="rounded-control border border-border-muted bg-surface-container p-sm">
      <div className="flex flex-wrap items-start justify-between gap-sm">
        <div className="grid gap-2xs">
          <p className="m-0 font-bold text-text">{invite.displaySpaceName}</p>
          <p className="m-0 text-label-sm text-text-secondary">
            {invite.inviterDisplayName
              ? `${roleLabel(invite.role)} invite from ${invite.inviterDisplayName}`
              : `${roleLabel(invite.role)} Space invite`}
          </p>
          {invite.rejoining ? (
            <p id={rejoinNoticeId} className="m-0 text-label-sm text-text">
              {`You are rejoining ${invite.displaySpaceName}. Your local documents and data in this Space will be updated if you accept.`}
            </p>
          ) : null}
          <p className="m-0 text-label-sm text-text-secondary">{invite.expiresAtLabel}</p>
        </div>
        <BusyButton
          type="button"
          busy={invite.isAccepting}
          className="button-primary aria-disabled:cursor-not-allowed aria-disabled:opacity-60"
          aria-describedby={invite.rejoining ? rejoinNoticeId : undefined}
          onClick={() => onAccept(invite.id)}
        >
          {invite.isAccepting ? "Accepting…" : "Accept"}
        </BusyButton>
      </div>
    </li>
  );
};

export const ProcessingInviteRow = ({ invite }: ProcessingInviteRowProps) => (
  <li className="rounded-control border border-border-muted bg-surface-container p-sm">
    <div className="flex flex-wrap items-center justify-between gap-sm">
      <div className="grid gap-2xs">
        <p className="m-0 font-bold text-text">{invite.displaySpaceName}</p>
        <p className="m-0 text-label-sm text-text-secondary">{roleLabel(invite.role)} invite</p>
      </div>
      <span aria-live="polite" aria-atomic="true" className="rounded-full border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm text-text-secondary">
        {invite.statusLabel}
      </span>
    </div>
  </li>
);

const roleLabel = (role: PendingInviteRowViewModel["role"]): string =>
  role.charAt(0).toUpperCase() + role.slice(1);
