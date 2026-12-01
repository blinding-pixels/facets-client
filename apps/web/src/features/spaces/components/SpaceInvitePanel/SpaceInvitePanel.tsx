import { useEffect, useId, useState } from "react";
import type { SpaceInviteViewModel } from "../../types";
import { SpaceFullDialog } from "../SpaceFullDialog";
import { BusyButton } from "../../../../ui/BusyButton";

interface SpaceInvitePanelProps {
  invite: SpaceInviteViewModel | null;
}

export const SpaceInvitePanel = ({ invite }: SpaceInvitePanelProps) => {
  const helperId = useId().replace(/:/g, "");
  const labelId = `space-invite-${helperId}`;
  const [email, setEmail] = useState("");
  const [selectedRole, setSelectedRole] = useState<
    SpaceInviteViewModel["defaultRole"]
  >(invite?.defaultRole ?? "member");

  useEffect(() => {
    if (!invite) {
      return;
    }

    if (!invite.availableRoles.includes(selectedRole)) {
      setSelectedRole(invite.defaultRole);
    }
  }, [invite, selectedRole]);

  if (!invite) {
    return null;
  }

  return (
    <>
      <section
        className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle"
        aria-labelledby={labelId}
      >
        <div>
          <h2
            id={labelId}
            className="m-0 font-serif text-heading-3 tracking-heading"
          >
            Invite
          </h2>
        </div>
        <form
          className="mt-md flex flex-wrap items-end gap-sm"
          aria-describedby={`${labelId}-status`}
          onSubmit={(event) => {
            event.preventDefault();
            if (
              !invite.canInvite ||
              invite.isSubmitting ||
              email.trim().length === 0
            ) {
              return;
            }
            void invite.submit(email, selectedRole).then((status) => {
              if (status !== "applied" && status !== "pending") {
                return;
              }

              setEmail("");
              setSelectedRole(invite.defaultRole);
            });
          }}
        >
          <div className="grid min-w-[18rem] flex-1 gap-2xs">
            <label
              htmlFor={`${labelId}-email`}
              className="text-label-sm font-bold uppercase tracking-wide text-text-secondary"
            >
              Email
            </label>
            <input
              id={`${labelId}-email`}
              type="email"
              placeholder="name@example.com"
              value={email}
              onChange={(event) => setEmail(event.target.value)}
              disabled={!invite.canInvite}
              readOnly={invite.isSubmitting}
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-container px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-80"
            />
          </div>
          <div className="grid w-40 gap-2xs">
            <label
              htmlFor={`${labelId}-role`}
              className="text-label-sm font-bold uppercase tracking-wide text-text-secondary"
            >
              Access
            </label>
            <select
              id={`${labelId}-role`}
              value={selectedRole}
              onChange={(event) =>
                setSelectedRole(
                  event.target.value as SpaceInviteViewModel["defaultRole"],
                )
              }
              disabled={!invite.canInvite || invite.isSubmitting}
              className="min-h-[var(--control-height)] rounded-control border border-border-muted bg-surface-container px-sm py-xs text-text disabled:cursor-not-allowed disabled:opacity-80"
            >
              {invite.availableRoles.map((role) => (
                <option key={role} value={role}>
                  {role.charAt(0).toUpperCase() + role.slice(1)}
                </option>
              ))}
            </select>
          </div>
          <BusyButton
            type="submit"
            disabled={!invite.canInvite || email.trim().length === 0}
            busy={invite.isSubmitting}
            className="button-primary"
          >
            {invite.isSubmitting ? "Inviting" : "Invite"}
          </BusyButton>
          <p
            id={`${labelId}-status`}
            role="status"
            aria-live="polite"
            className="m-0 basis-full text-label-sm text-text-secondary"
          >
            {invite.statusMessage ?? inviteStatusCopy(invite)}
          </p>
        </form>
      </section>
      {invite.blockingReason ? (
        <SpaceFullDialog
          reason={invite.blockingReason}
          recovery={invite.recovery}
          onClose={invite.dismissBlockingReason}
        />
      ) : null}
    </>
  );
};

const inviteStatusCopy = (invite: SpaceInviteViewModel): string => {
  if (invite.canInvite) {
    return invite.helperText;
  }
  switch (invite.unavailableReason) {
    case "owner-authority-required":
      return "Only Space owners and admins can invite.";
    case "member-limit-exceeded":
      return "Account collaborator limit reached for this invite.";
    case "space-joining":
      return invite.helperText;
    default:
      return "Invites unavailable.";
  }
};
