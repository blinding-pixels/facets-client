import type { ReactNode } from "react";

interface ShellStateFrameProps {
  actions?: ReactNode;
  description?: string;
  heading: string;
}

export const ShellStateFrame = ({ actions, description, heading }: ShellStateFrameProps) => (
  <section
    className="card-folded grid max-w-3xl gap-md bg-surface-container p-xl"
    aria-labelledby="shell-state-heading"
  >
    <div className="grid gap-sm">
      <h1 id="shell-state-heading" className="m-0 font-serif text-heading-1 tracking-heading">
        {heading}
      </h1>
      {description ? <p className="m-0 text-text-secondary">{description}</p> : null}
    </div>
    {actions ? <div className="flex flex-wrap gap-sm">{actions}</div> : null}
  </section>
);
