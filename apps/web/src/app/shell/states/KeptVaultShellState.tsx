import { ShellStateFrame } from "./ShellStateFrame";
import { BusyButton } from "../../../ui/BusyButton";

interface KeptVaultShellStateProps {
  description: string;
  isSettingAside: boolean;
  isMovingHere: boolean;
  onMoveHere: () => void;
  onSetUpThisMac: () => void;
}

export const KeptVaultShellState = ({
  description,
  isSettingAside,
  isMovingHere,
  onMoveHere,
  onSetUpThisMac,
}: KeptVaultShellStateProps) => (
  <ShellStateFrame
    heading="Your Facets data is safe"
    description={description}
    actions={
      <div className="grid gap-xs">
        <p className="m-0 text-text-secondary">
          Facets leaves this data exactly as it is. If it came from your other Mac, move your account here: your recovery phrase opens it and this Mac takes over. Or set this Mac up from scratch: Facets moves this data aside, untouched.
        </p>
        <div className="flex flex-wrap gap-xs">
          <BusyButton
            type="button"
            data-route-focus-target="true"
            className="button-primary"
            busy={isMovingHere || isSettingAside}
            aria-busy={isMovingHere}
            onClick={onMoveHere}
          >
            {isMovingHere ? "Moving your account here…" : "Move my account to this Mac"}
          </BusyButton>
          <BusyButton
            type="button"
            className="button-secondary"
            busy={isMovingHere || isSettingAside}
            aria-busy={isSettingAside}
            onClick={onSetUpThisMac}
          >
            {isSettingAside ? "Setting up this Mac…" : "Set up this Mac from scratch"}
          </BusyButton>
        </div>
      </div>
    }
  />
);
