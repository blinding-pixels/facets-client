import { useRef, useState } from "react";
import type { SpaceInviteRoleDto } from "@facets/contracts";
import { ProfileAvatarVisual } from "../../../../ui/ProfileAvatarVisual";
import type {
  SpaceManualVerificationViewModel,
  SpaceMemberViewModel,
  SpaceOpenInviteViewModel
} from "../../types";
import { BusyButton } from "../../../../ui/BusyButton";
import { inviteDeliveryCopy } from "../../runtime/authorityCopy";
import { focusNextFrame } from "../../../../ui/deferredFocus";

interface SpaceMembersPanelProps {
  manualVerification: SpaceManualVerificationViewModel | null;
  memberStatusMessage: string | null;
  members: SpaceMemberViewModel[];
  openInvites: SpaceOpenInviteViewModel[];
  onBeginVerification: (memberId: string) => void;
  onRemove: (memberId: string) => Promise<void>;
  onUpdateRole: (memberId: string, role: SpaceInviteRoleDto) => Promise<void>;
}

const roleToneClassNames: Record<SpaceMemberViewModel["role"], string> = {
  owner: "facet-plum",
  admin: "facet-teal",
  member: "facet-indigo",
  viewer: "bg-surface-highest text-text-secondary"
};

export const SpaceMembersPanel = ({
  manualVerification,
  memberStatusMessage,
  members,
  openInvites,
  onBeginVerification,
  onRemove,
  onUpdateRole
}: SpaceMembersPanelProps) => {
  const [confirmingRemoveMemberId, setConfirmingRemoveMemberId] = useState<string | null>(null);
  const [roleDraft, setRoleDraft] = useState<{ memberId: string; role: SpaceInviteRoleDto } | null>(null);
  const headingRef = useRef<HTMLHeadingElement | null>(null);
  const statusRef = useRef<HTMLParagraphElement | null>(null);
  const removeButtonRefs = useRef(new Map<string, HTMLButtonElement>());
  const roleSelectRefs = useRef(new Map<string, HTMLSelectElement>());

  const registerRemoveButton = (memberId: string) => (node: HTMLButtonElement | null) => {
    if (node) {
      removeButtonRefs.current.set(memberId, node);
    } else {
      removeButtonRefs.current.delete(memberId);
    }
  };
  const registerRoleSelect = (memberId: string) => (node: HTMLSelectElement | null) => {
    if (node) {
      roleSelectRefs.current.set(memberId, node);
    } else {
      roleSelectRefs.current.delete(memberId);
    }
  };
  const focusAfterMemberAction = (origin: Element | null, memberId: string, preferred: "remove" | "role") => {
    focusNextFrame(() => {
      const rowControl =
        preferred === "role"
          ? roleSelectRefs.current.get(memberId) ?? removeButtonRefs.current.get(memberId)
          : removeButtonRefs.current.get(memberId) ?? roleSelectRefs.current.get(memberId);
      return rowControl ?? statusRef.current ?? headingRef.current;
    }, origin);
  };
  const confirmRemove = async (memberId: string) => {
    setRoleDraft((current) => (current?.memberId === memberId ? null : current));
    const origin = document.activeElement;
    await onRemove(memberId);
    setConfirmingRemoveMemberId((current) => (current === memberId ? null : current));
    focusAfterMemberAction(origin, memberId, "remove");
  };
  const confirmRoleChange = async (memberId: string, role: SpaceInviteRoleDto) => {
    const origin = document.activeElement;
    await onUpdateRole(memberId, role);
    setRoleDraft((current) => (current?.memberId === memberId ? null : current));
    focusAfterMemberAction(origin, memberId, "role");
  };

  return (
  <section className="rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby="space-members-heading">
    <div>
      <h2 id="space-members-heading" ref={headingRef} tabIndex={-1} className="m-0 font-serif text-heading-3 tracking-heading">
        Members
      </h2>
    </div>
    {memberStatusMessage ? (
      <p id="space-members-status" ref={statusRef} tabIndex={-1} role="status" aria-live="polite" className="mb-0 mt-sm text-label-sm text-text-secondary">
        {memberStatusMessage}
      </p>
    ) : null}
    <ul className="m-0 mt-md grid list-none gap-sm p-0" aria-label="Space members">
      {members.map((member) => {
        const roleSelectId = `member-role-${member.id}`;
        const roleDraftForMember = roleDraft?.memberId === member.id ? roleDraft : null;
        const isConfirmingRemove = confirmingRemoveMemberId === member.id;
        const actionDescriptionIds = [
          member.canRemove ? `member-remove-${member.id}` : null,
          memberStatusMessage ? "space-members-status" : null
        ].filter(Boolean).join(" ") || undefined;

        return (
        <li key={member.id} className="rounded-control border border-border-muted bg-surface-container p-sm">
          <div className="flex flex-wrap items-start justify-between gap-sm">
            <div className="flex items-start gap-sm">
              {member.pictureDataUrl ? (
                <ProfileAvatarVisual
                  dataUrl={member.pictureDataUrl}
                  displayName={member.name}
                  initials=""
                  sizeClassName="h-[calc(var(--space-xl)+var(--space-sm))] w-[calc(var(--space-xl)+var(--space-sm))] text-body-sm"
                />
              ) : null}
              <div>
                <div className="flex flex-wrap items-center gap-xs">
                  <p className="m-0 font-bold text-text">{member.name}</p>
                  <span className={`rounded-full px-sm py-2xs text-label-sm font-bold ${roleToneClassNames[member.role]}`}>
                    {roleLabel(member.role)}
                  </span>
                </div>
                {member.email ? (
                  <p className="mb-0 mt-2xs text-label-sm text-text-secondary">{member.email}</p>
                ) : null}
              </div>
            </div>
            <div className="flex flex-wrap items-start gap-xs">
              {member.roleChange ? (
                <div className="grid min-w-40 gap-2xs">
                  <label htmlFor={roleSelectId} className="text-label-sm font-bold text-text-secondary">
                    Role
                  </label>
                  <select
                    id={roleSelectId}
                    ref={registerRoleSelect(member.id)}
                    value={roleDraftForMember?.role ?? member.role}
                    disabled={member.roleChange.isUpdating || member.isRemoving}
                    aria-label={`Role for ${member.name}`}
                    aria-describedby={memberStatusMessage ? "space-members-status" : undefined}
                    className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-wait disabled:opacity-70"
                    onChange={(event) => {
                      const nextRole = event.currentTarget.value as SpaceInviteRoleDto;
                      setConfirmingRemoveMemberId(null);
                      setRoleDraft(nextRole === member.role ? null : { memberId: member.id, role: nextRole });
                    }}
                  >
                    {member.roleChange.availableRoles.map((role) => (
                      <option key={role} value={role}>
                        {roleLabel(role)}
                      </option>
                    ))}
                  </select>
                  {roleDraftForMember ? (
                    <div className="flex flex-wrap gap-2xs" role="group" aria-label={`Confirm role change for ${member.name}`}>
                      <BusyButton
                        type="button"
                        busy={member.roleChange.isUpdating}
                        aria-describedby={memberStatusMessage ? "space-members-status" : undefined}
                        className="button-primary"
                        onClick={() => void confirmRoleChange(member.id, roleDraftForMember.role)}
                      >
                        {member.roleChange.isUpdating ? "Updating" : "Confirm role"}
                      </BusyButton>
                      <button
                        type="button"
                        disabled={member.roleChange.isUpdating}
                        className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm text-text-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-wait disabled:opacity-70"
                        onClick={() => setRoleDraft(null)}
                      >
                        Cancel
                      </button>
                    </div>
                  ) : null}
                </div>
              ) : null}
              {member.canVerify ? (
                <BusyButton
                  type="button"
                  busy={member.isVerificationStarting}
                  aria-label={`${member.isVerificationStarting ? "Starting" : "Verify"} ${member.name}`}
                  aria-describedby={memberStatusMessage ? "space-members-status" : undefined}
                  className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:cursor-wait aria-disabled:opacity-70"
                  onClick={() => onBeginVerification(member.id)}
                >
                  {member.isVerificationStarting ? "Starting" : "Verify"}
                </BusyButton>
              ) : null}
              {member.canRemove ? (
                isConfirmingRemove ? (
                  <div className="grid gap-2xs" role="group" aria-label={`Confirm removal for ${member.name}`}>
                    <p id={`member-remove-confirm-${member.id}`} className="m-0 text-label-sm text-text-secondary">
                      Remove {member.name} from this Space?
                    </p>
                    <div className="flex flex-wrap gap-2xs">
                      <BusyButton
                        type="button"
                        busy={member.isRemoving}
                        aria-describedby={`member-remove-confirm-${member.id}${memberStatusMessage ? " space-members-status" : ""}`}
                        className="rounded-control border border-danger/35 bg-surface-highest px-sm py-2xs text-label-sm font-bold text-danger focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-wait disabled:opacity-70"
                        onClick={() => void confirmRemove(member.id)}
                      >
                        {member.isRemoving ? "Removing" : "Confirm remove"}
                      </BusyButton>
                      <button
                        type="button"
                        disabled={member.isRemoving}
                        className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm text-text-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-wait disabled:opacity-70"
                        onClick={() => setConfirmingRemoveMemberId(null)}
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                ) : (
                  <BusyButton
                    type="button"
                    ref={registerRemoveButton(member.id)}
                    busy={member.isRemoving}
                    aria-label={`${member.isRemoving ? "Removing" : "Remove"} ${member.name}`}
                    aria-describedby={actionDescriptionIds}
                    className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm text-text-secondary hover:bg-(--color-row-hover) focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring disabled:cursor-wait disabled:opacity-70"
                    onClick={() => {
                      setRoleDraft(null);
                      setConfirmingRemoveMemberId(member.id);
                    }}
                  >
                    {member.isRemoving ? "Removing" : "Remove"}
                  </BusyButton>
                )
              ) : null}
            </div>
          </div>
          {member.canRemove ? (
            <p id={`member-remove-${member.id}`} className="sr-only">
              You'll be asked to confirm.
            </p>
          ) : null}
        </li>
        );
      })}
    </ul>
    {openInvites.length > 0 ? (
      <ul className="m-0 mt-sm grid list-none gap-xs p-0" aria-label="Invited, not joined yet">
        {openInvites.map((invite) => (
          <li key={invite.id} className="flex flex-wrap items-center justify-between gap-sm rounded-control border border-dashed border-border-muted px-sm py-xs">
            <div className="min-w-0">
              <p className="m-0 text-label-sm font-bold text-text">New Facets Member</p>
              {invite.email ? <p className="m-0 truncate text-label-sm text-text-secondary">{invite.email}</p> : null}
            </div>
            <p className="m-0 text-label-sm text-text-secondary">
              {invite.delivery === "sent"
                ? `Invited as ${roleLabel(invite.role)}. Uses a seat until they join or the invite expires.`
                : inviteDeliveryCopy(invite.delivery)}
            </p>
            {invite.onShowSpaceFull ? (
              <button type="button" className="button-secondary" onClick={invite.onShowSpaceFull}>
                {invite.delivery === "space-full" ? "Space is full" : "Billing needs attention"}
              </button>
            ) : null}
          </li>
        ))}
      </ul>
    ) : null}
    {manualVerification ? (
      <div className="mt-md border-t border-border-muted pt-md" aria-labelledby="manual-verification-heading">
        <div className="flex flex-wrap items-start justify-between gap-sm">
          <div>
            <h3 id="manual-verification-heading" className="m-0 text-heading-4">
              Verify {manualVerification.memberName}
            </h3>
          </div>
          <p className="m-0 text-label-sm text-text-secondary">{manualVerification.expiresAtLabel}</p>
        </div>
        <p className="mb-0 mt-sm text-label-sm text-text-secondary">
          Compare the words in the window that opened.
        </p>
        <p id="manual-verification-status" role="status" aria-live="polite" className="mb-0 mt-sm text-label-sm text-text-secondary">
          {manualVerification.statusMessage ?? manualVerification.expiresAtLabel}
        </p>
        <div className="mt-sm flex flex-wrap gap-xs">
          <BusyButton
            type="button"
            busy={manualVerification.isConfirming}
            aria-describedby="manual-verification-status"
            className="button-primary aria-disabled:cursor-wait aria-disabled:opacity-70"
            onClick={() => void manualVerification.onConfirm()}
          >
            {manualVerification.isConfirming ? "Confirming" : "Confirm"}
          </BusyButton>
          <BusyButton
            type="button"
            busy={manualVerification.isConfirming}
            aria-describedby="manual-verification-status"
            className="rounded-control border border-border-muted bg-surface-highest px-sm py-2xs text-label-sm font-bold text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:cursor-wait aria-disabled:opacity-70"
            onClick={() => void manualVerification.onRestart()}
          >
            Restart
          </BusyButton>
          <BusyButton
            type="button"
            busy={manualVerification.isConfirming}
            className="rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm text-text-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring aria-disabled:cursor-wait aria-disabled:opacity-70"
            onClick={manualVerification.onCancel}
          >
            Cancel
          </BusyButton>
        </div>
      </div>
    ) : null}
  </section>
  );
};

const roleLabel = (role: SpaceMemberViewModel["role"] | SpaceInviteRoleDto): string =>
  role.charAt(0).toUpperCase() + role.slice(1);
