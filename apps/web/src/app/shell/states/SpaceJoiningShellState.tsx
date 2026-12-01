import { ShellStateFrame } from "./ShellStateFrame";

interface SpaceJoiningShellStateProps {
  spaceName: string;
}

export const SpaceJoiningShellState = ({ spaceName }: SpaceJoiningShellStateProps) => (
  <ShellStateFrame
    heading={`Joining ${spaceName}`}
    description="This Space opens as soon as it arrives on this device."
  />
);
