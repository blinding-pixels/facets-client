import { useId, useState } from "react";
import type { ReminderSnoozeDto } from "@facets/contracts";
import { deviceTimeZone, zonedWallClockInstant } from "../../../../domains/date-time";
import { BusyButton } from "../../../../ui/BusyButton";

interface ReminderTimeActionsProps {
  title: string;
  busy?: boolean;
  disabled?: boolean;
  onSnooze: (until: ReminderSnoozeDto) => void;
  onClear: () => void;
}

const buttonClass =
  "rounded-control border border-border-muted bg-surface px-sm py-2xs text-label-sm font-semibold text-text";

export const ReminderTimeActions = ({ title, busy = false, disabled = false, onSnooze, onClear }: ReminderTimeActionsProps) => {
  const [picking, setPicking] = useState(false);
  const [at, setAt] = useState("");
  const inputId = useId();
  const button = (label: string, onClick: () => void) => (
    <BusyButton type="button" disabled={disabled} busy={busy} className={buttonClass} onClick={onClick}>
      {label}
    </BusyButton>
  );
  return (
    <>
      {button("Snooze 1 hour", () => onSnooze({ kind: "inAnHour" }))}
      {button("Snooze until tomorrow", () => onSnooze({ kind: "tomorrow", deviceTimeZone: deviceTimeZone() }))}
      {button("Clear", onClear)}
      {picking ? (
        <form
          className="flex flex-wrap items-center gap-xs"
          onSubmit={(event) => {
            event.preventDefault();
            const picked = zonedWallClockInstant(at);
            if (picked) {
              setPicking(false);
              onSnooze({ kind: "at", at: picked.toISOString() });
            }
          }}
        >
          <label htmlFor={inputId} className="text-label-sm">
            New time for {title}
          </label>
          <input id={inputId} type="datetime-local" required value={at} onChange={(event) => setAt(event.target.value)} />
          <button type="submit" className={buttonClass} disabled={disabled}>
            Save
          </button>
          <button type="button" className={buttonClass} onClick={() => setPicking(false)}>
            Cancel
          </button>
        </form>
      ) : (
        button("Reschedule", () => setPicking(true))
      )}
    </>
  );
};
