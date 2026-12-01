import { useId } from "react";

interface SharedDeferredSurfaceProps {
  title: string;
  copy: string;
}

export const SharedDeferredSurface = ({ title, copy }: SharedDeferredSurfaceProps) => {
  const headingId = useId();

  return (
    <section className="grid gap-sm rounded-panel border border-border-muted bg-surface p-md shadow-soft-subtle" aria-labelledby={headingId}>
      <div className="grid gap-2xs">
        <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
          {title}
        </h2>
      </div>
      <p className="m-0 text-body-sm text-text-secondary">{copy}</p>
    </section>
  );
};
