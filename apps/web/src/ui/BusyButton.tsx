import type { ComponentPropsWithRef } from "react";

type BusyButtonProps = Omit<ComponentPropsWithRef<"button">, "aria-disabled"> & {
  busy: boolean;
};

export const BusyButton = ({ busy, onClick, ...props }: BusyButtonProps) => (
  <button
    {...props}
    aria-disabled={busy || undefined}
    onClick={(event) => {
      if (busy) {
        event.preventDefault();
        return;
      }
      onClick?.(event);
    }}
  />
);
