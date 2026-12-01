import { useId, useRef } from "react";
import { ModalDialog } from "../../../../ui/ModalDialog";
import type {
  SpaceInviteBlockingReason,
  SpaceInviteRecoveryViewModel,
} from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";

interface SpaceFullDialogProps {
  reason: SpaceInviteBlockingReason;
  recovery: SpaceInviteRecoveryViewModel;
  onClose: () => void;
}

const roleLabel = (role: string): string =>
  role.charAt(0).toUpperCase() + role.slice(1);

export const SpaceFullDialog = ({
  reason,
  recovery,
  onClose,
}: SpaceFullDialogProps) => {
  const headingId = useId();
  const descriptionId = useId();
  const statusId = useId();
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const lapsed = reason === "subscription-lapsed";
  const canSendAgain = lapsed || recovery.seatFreed;

  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      initialFocusRef={closeButtonRef}
      onDismiss={onClose}
      restoreFocusOnClose
      size="compact"
    >
      <header className="grid gap-2xs">
        <h2
          id={headingId}
          className="m-0 font-serif text-heading-2 tracking-heading"
        >
          {lapsed ? "Your subscription lapsed" : "This Space is full"}
        </h2>
        <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
          {lapsed
            ? recovery.canManageBilling
              ? "Renew the subscription to send this invite."
              : "Ask the Space owner to renew the subscription to send this invite."
            : "Free a seat or add seats to send this invite."}
        </p>
      </header>
      {!lapsed && recovery.openInvites.length > 0 ? (
        <section className="grid gap-2xs" aria-label="Invites not yet accepted">
          <h3 className="m-0 text-label-sm font-bold text-text">
            Invites not yet accepted
          </h3>
          <ul className="m-0 grid list-none gap-2xs p-0">
            {recovery.openInvites.map((invite) => (
              <li
                key={invite.id}
                className="flex flex-wrap items-center justify-between gap-sm"
              >
                <span className="text-body-sm text-text">
                  {invite.email ?? "New Facets Member"}
                  <span className="text-text-secondary">
                    {` · ${roleLabel(invite.role)}`}
                  </span>
                </span>
                <BusyButton
                  type="button"
                  className="button-secondary"
                  busy={invite.isCancelling}
                  aria-describedby={statusId}
                  onClick={() => void recovery.onCancelInvite(invite.id)}
                >
                  {invite.isCancelling ? "Cancelling" : "Cancel invite"}
                </BusyButton>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {!lapsed && recovery.removableMembers.length > 0 ? (
        <section className="grid gap-2xs" aria-label="Members">
          <h3 className="m-0 text-label-sm font-bold text-text">Members</h3>
          <ul className="m-0 grid list-none gap-2xs p-0">
            {recovery.removableMembers.map((member) => (
              <li
                key={member.id}
                className="flex flex-wrap items-center justify-between gap-sm"
              >
                <span className="text-body-sm text-text">{member.name}</span>
                <BusyButton
                  type="button"
                  className="button-secondary"
                  busy={member.isRemoving}
                  aria-describedby={statusId}
                  onClick={() => void recovery.onRemoveMember(member.id)}
                >
                  {member.isRemoving ? "Removing" : "Remove"}
                </BusyButton>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      <p
        id={statusId}
        role="status"
        aria-live="polite"
        className="m-0 text-label-sm text-text-secondary"
      >
        {recovery.statusMessage ?? ""}
      </p>
      <div className="flex flex-wrap justify-end gap-sm">
        <button
          ref={closeButtonRef}
          type="button"
          onClick={onClose}
          className="button-secondary"
        >
          Close
        </button>
        {recovery.canManageBilling ? (
          <BusyButton
            type="button"
            className="button-secondary"
            busy={recovery.isOpeningBilling}
            onClick={() => void recovery.onOpenBilling()}
          >
            {recovery.isOpeningBilling
              ? "Opening billing"
              : lapsed
                ? "Renew"
                : "Add seats"}
          </BusyButton>
        ) : null}
        {canSendAgain && recovery.refusedInviteEmail ? (
          <button
            type="button"
            className="button-primary"
            onClick={() => void recovery.onSendAgain()}
          >
            {`Send invite to ${recovery.refusedInviteEmail}`}
          </button>
        ) : null}
      </div>
    </ModalDialog>
  );
};
