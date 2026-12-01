import type { ReactNode } from "react";

export type OnboardingStepId = "profile" | "unlock" | "recovery" | "finish";

interface OnboardingFrameProps {
  activeStep: OnboardingStepId;
  children: ReactNode;
  completedSteps: OnboardingStepId[];
  errorMessage?: string | null;
}

const steps: ReadonlyArray<{ id: OnboardingStepId; label: string }> = [
  { id: "profile", label: "Profile" },
  { id: "unlock", label: "Unlock" },
  { id: "recovery", label: "Recovery" },
  { id: "finish", label: "Finish" }
];

export const OnboardingFrame = ({
  activeStep,
  children,
  completedSteps,
  errorMessage
}: OnboardingFrameProps) => {
  const completed = new Set(completedSteps);

  return (
    <div className="grid w-full max-w-[var(--account-setup-max-w)] grid-cols-[minmax(12rem,16rem)_minmax(0,1fr)] gap-lg">
      <aside
        className="grid content-start gap-lg rounded-panel border border-border-muted bg-surface-low p-md shadow-soft-subtle"
        aria-label="Setup progress"
      >
        <div className="grid gap-2xs">
          <p className="m-0 text-label-sm font-bold uppercase text-text-secondary">
            Local setup
          </p>
          <p className="m-0 font-serif text-heading-2">
            Facets
          </p>
        </div>
        <ol className="m-0 grid list-none gap-xs p-0" aria-label="Setup steps">
          {steps.map((step, index) => {
            const state = step.id === activeStep
              ? "current"
              : completed.has(step.id)
                ? "complete"
                : "upcoming";

            return (
              <li
                key={step.id}
                aria-current={state === "current" ? "step" : undefined}
                className={`grid grid-cols-[auto_minmax(0,1fr)] items-center gap-xs rounded-control border px-sm py-xs ${
                  state === "current"
                    ? "selected-ribbon border-border-muted"
                    : "border-border-muted bg-surface-container text-text-secondary"
                }`}
              >
                <span
                  className={`inline-flex h-lg w-lg items-center justify-center rounded-control text-label-sm font-bold ${
                    state === "complete"
                      ? "facet-moss"
                      : state === "current"
                        ? "bg-surface-highest text-text"
                        : "bg-surface-low text-text-secondary"
                  }`}
                  aria-hidden="true"
                >
                  {index + 1}
                </span>
                <span className="grid min-w-0 gap-3xs">
                  <span className="truncate font-bold">{step.label}</span>
                  <span className="text-label-sm">{stepStatusLabel(state)}</span>
                </span>
              </li>
            );
          })}
        </ol>
      </aside>
      <section
        className="grid min-w-0 content-start gap-md rounded-panel border border-border-muted bg-surface p-lg shadow-soft-subtle"
        aria-label="Account setup step"
      >
        {errorMessage ? (
          <p
            className="m-0 rounded-control border border-danger bg-danger-subtle px-sm py-xs text-label-sm text-text"
            role="alert"
          >
            {errorMessage}
          </p>
        ) : null}
        {children}
      </section>
    </div>
  );
};

const stepStatusLabel = (state: "complete" | "current" | "upcoming"): string => {
  switch (state) {
    case "complete":
      return "Done";
    case "current":
      return "Current";
    case "upcoming":
      return "Next";
  }
};
