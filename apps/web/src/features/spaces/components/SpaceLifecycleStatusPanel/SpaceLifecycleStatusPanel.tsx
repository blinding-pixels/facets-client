import { useId } from "react";
import type { SpaceLifecycleStatusViewModel } from "../../types";
import { BILLING_TROUBLE_COPY } from "../../runtime/authorityCopy";

interface SpaceLifecycleStatusPanelProps {
  status: SpaceLifecycleStatusViewModel;
}

export const SpaceLifecycleStatusPanel = ({ status }: SpaceLifecycleStatusPanelProps) => {
  const id = useId().replace(/:/g, "");
  const headingId = `space-lifecycle-heading-${id}`;

  if (!status.admission) {
    return null;
  }

  return (
    <section
      className="rounded-panel border border-border-muted bg-surface-container p-md shadow-soft-subtle"
      aria-labelledby={headingId}
    >
      <div className="grid gap-sm">
        <div>
          <h2 id={headingId} className="m-0 font-serif text-heading-3 tracking-heading">
            Attention needed
          </h2>
        </div>

        <output className="grid gap-xs" aria-live="polite">
          <StatusBlock
            title="Membership change blocked"
            copy={admissionCopy(status.admission.reason)}
          />
        </output>
      </div>
    </section>
  );
};

interface StatusBlockProps {
  title: string;
  copy: string;
}

const StatusBlock = ({ title, copy }: StatusBlockProps) => (
  <div className="rounded-control border border-border-muted bg-surface-low px-md py-sm">
    <p className="m-0 font-bold text-text">{title}</p>
    <p className="m-0 mt-2xs text-label-sm text-text-secondary">{copy}</p>
  </div>
);

type SpaceAdmissionStatus = NonNullable<SpaceLifecycleStatusViewModel["admission"]>;

const admissionCopy = (reason: SpaceAdmissionStatus["reason"]): string => {
  switch (reason) {
    case "member-limit-exceeded":
      return "This account reached its member limit. Free capacity, then this membership change can continue.";
    case "seat-overage":
      return "This Space is full. Add seats or remove members, then try again.";
    default:
      return BILLING_TROUBLE_COPY;
  }
};
