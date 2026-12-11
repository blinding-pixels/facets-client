import { useId, useRef, useState, type KeyboardEvent } from "react";
import type { SpaceOperationalAssigneeDto } from "@facets/contracts";
import { useMembersOfSpace } from "../../runtime/spaceMembers";

interface AssigneePickerProps {
  spaceId: string;
  assignees: readonly SpaceOperationalAssigneeDto[];
  disabled?: boolean;
  busy?: boolean;
  onAssign: (assigneeMemberIds: string[]) => void;
}

const names = new Intl.ListFormat("en", { type: "conjunction" });

export const assigneeLabel = (assignees: readonly SpaceOperationalAssigneeDto[]): string =>
  assignees.length === 0
    ? "For anyone in the Space"
    : `For ${names.format(assignees.map((assignee) => (assignee.isMe ? "you" : assignee.name)))}`;

const buttonClass =
  "rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const AssigneePicker = ({ spaceId, assignees, disabled = false, busy = false, onAssign }: AssigneePickerProps) => {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const toggleRef = useRef<HTMLButtonElement>(null);
  const label = assigneeLabel(assignees);

  if (disabled) {
    return <span className="text-label-sm text-text-secondary">{label}</span>;
  }

  return (
    <div className="grid justify-items-start gap-2xs">
      <button
        ref={toggleRef}
        type="button"
        className={buttonClass}
        aria-expanded={open}
        aria-controls={panelId}
        aria-label={`${label}, change who it's for`}
        onClick={() => setOpen((current) => !current)}
      >
        {label}
      </button>
      {open ? (
        <AssigneeChoices
          id={panelId}
          spaceId={spaceId}
          assignees={assignees}
          busy={busy}
          onAssign={onAssign}
          onClose={() => {
            setOpen(false);
            toggleRef.current?.focus();
          }}
        />
      ) : null}
    </div>
  );
};

interface AssigneeChoicesProps extends Omit<AssigneePickerProps, "disabled"> {
  id: string;
  onClose: () => void;
}

const AssigneeChoices = ({ id, spaceId, assignees, busy = false, onAssign, onClose }: AssigneeChoicesProps) => {
  const members = useMembersOfSpace(spaceId);
  const chosen = assignees.map((assignee) => assignee.memberId);
  const choices = [
    ...members,
    ...assignees.filter((assignee) => !members.some((member) => member.memberId === assignee.memberId))
  ];
  const closeOnEscape = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      onClose();
    }
  };

  return (
    <fieldset
      id={id}
      aria-busy={busy || undefined}
      className="m-0 grid gap-2xs rounded-control border border-border-muted bg-surface p-xs"
    >
      <legend className="sr-only">Who it&apos;s for</legend>
      {choices.length === 0 ? (
        <p className="m-0 text-label-sm text-text-secondary">Nobody else is in this Space yet.</p>
      ) : (
        choices.map((member) => {
          const checked = chosen.includes(member.memberId);
          return (
            <label key={member.memberId} className="flex items-center gap-xs text-body-sm text-text">
              <input
                type="checkbox"
                className="focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                checked={checked}
                aria-disabled={busy || undefined}
                onKeyDown={closeOnEscape}
                onChange={() => {
                  if (busy) {
                    return;
                  }
                  onAssign(
                    checked ? chosen.filter((memberId) => memberId !== member.memberId) : [...chosen, member.memberId]
                  );
                }}
              />
              {member.name}
            </label>
          );
        })
      )}
    </fieldset>
  );
};
