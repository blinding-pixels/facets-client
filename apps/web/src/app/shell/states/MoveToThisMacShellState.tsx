import { ShellStateFrame } from "./ShellStateFrame";
import { devicePlatform } from "../../../platform/shell";
import { BusyButton } from "../../../ui/BusyButton";

interface MoveToThisMacShellStateProps {
  feedback: { message: string } | null;
  isOpening: boolean;
  onOpenWithRecoveryPhrase: () => void;
}

export const MoveToThisMacShellState = ({
  feedback,
  isOpening,
  onOpenWithRecoveryPhrase,
}: MoveToThisMacShellStateProps) => (
  <ShellStateFrame
    heading="Your Facets data is ready to move here"
    description={`Sign in to Facets in the browser, then enter your recovery phrase. ${devicePlatform.ThisDevice} becomes your Facets ${devicePlatform.deviceNoun} and ${devicePlatform.otherDevice} stops opening your data.`}
    actions={
      <div className="grid gap-xs">
        <BusyButton
          type="button"
          data-route-focus-target="true"
          className="button-primary w-fit"
          busy={isOpening}
          aria-busy={isOpening}
          onClick={onOpenWithRecoveryPhrase}
        >
          {isOpening ? "Opening your data…" : "Open with recovery phrase"}
        </BusyButton>
        <p
          className={`m-0 text-label-sm ${feedback ? "text-text-secondary" : "sr-only"}`}
          role="status"
          aria-live="polite"
        >
          {feedback?.message ?? ""}
        </p>
      </div>
    }
  />
);
