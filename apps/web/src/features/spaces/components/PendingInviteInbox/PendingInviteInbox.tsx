import { useId, useRef } from "react";
import type { PendingInviteInboxViewModel } from "../../types";
import { PendingInviteRow, ProcessingInviteRow } from "../PendingInviteRow";
import { PendingInviteEmptyState } from "../PendingInviteStates";

interface PendingInviteInboxProps {
  inbox: PendingInviteInboxViewModel;
}

export const PendingInviteInbox = ({ inbox }: PendingInviteInboxProps) => {
  const id = useId().replace(/:/g, "");
  const headingId = `pending-invite-inbox-${id}`;
  const headingRef = useRef<HTMLHeadingElement | null>(null);
  const hasRows = inbox.items.length > 0 || inbox.processing.length > 0;
  const showDiscoveryMessage = !hasRows && !inbox.isUnavailable && Boolean(inbox.discoveryMessage);

  const accept = (inviteId: string): void => {
    void inbox.accept(inviteId).then((result) => {
      if (result === "applied") {
        headingRef.current?.focus();
      }
    });
  };

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
      aria-labelledby={headingId}
    >
      <div>
        <h2
          id={headingId}
          ref={headingRef}
          tabIndex={-1}
          className="m-0 font-serif text-heading-3 tracking-heading focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
        >
          Pending invites
        </h2>
      </div>
      <p className="mb-0 mt-sm text-text-secondary">
        Space invites appear after your account email is verified.
      </p>
      <div className="mt-md grid gap-sm">
        {inbox.isUnavailable && !hasRows ? null : showDiscoveryMessage ? (
          <p
            role="status"
            aria-live="polite"
            className="m-0 rounded-control border border-dashed border-border-muted bg-surface-container p-sm text-text-secondary"
          >
            {inbox.discoveryMessage}
          </p>
        ) : hasRows ? (
          <>
            {inbox.items.length > 0 ? (
              <ul className="m-0 grid list-none gap-sm p-0" aria-label="Pending Space invites">
                {inbox.items.map((invite) => (
                  <PendingInviteRow key={invite.id} invite={invite} onAccept={accept} />
                ))}
              </ul>
            ) : null}
            {inbox.processing.length > 0 ? (
              <ul className="m-0 grid list-none gap-sm p-0" aria-label="Accepted Space invites">
                {inbox.processing.map((invite) => (
                  <ProcessingInviteRow key={invite.id} invite={invite} />
                ))}
              </ul>
            ) : null}
          </>
        ) : (
          <PendingInviteEmptyState />
        )}
        <p role="status" aria-live="polite" aria-atomic="true" className="m-0 text-label-sm text-text-secondary">
          {inbox.statusMessage ?? ""}
        </p>
      </div>
    </section>
  );
};
