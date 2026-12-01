import type { AccountBootstrapStatusDto } from "@facets/contracts";
import type { Ref } from "react";
import type { DerivedAccountStatusView } from "../../runtime";

interface AccountStatusSummaryProps {
  headingRef?: Ref<HTMLHeadingElement>;
  status: AccountBootstrapStatusDto;
  view: DerivedAccountStatusView;
}

export const AccountStatusSummary = ({
  headingRef,
  status,
  view
}: AccountStatusSummaryProps) => (
  <>
    <div className="grid gap-xs">
      <h3
        id="account-status-heading"
        ref={headingRef}
        tabIndex={-1}
        className="m-0 text-title-sm text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
      >
        Account
      </h3>
      <div className="cluster gap-xs">
        {view.statusLabel ? <span className="facet-chip facet-moss">{view.statusLabel}</span> : null}
        {status.recoveryPhrase.confirmedAt || status.recoveryPhrase.state === "confirmed" ? null : (
          <span className="facet-chip facet-indigo">Recovery not set up yet</span>
        )}
      </div>
    </div>

    {view.detail ? (
      <p className="m-0 text-label-sm text-text-secondary">
        {view.detail}
      </p>
    ) : null}

    <details className="grid gap-xs rounded-control border border-border-muted bg-surface-low px-sm py-xs text-label-sm">
      <summary className="font-medium text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring">
        Details
      </summary>
      <dl className="mt-xs grid gap-2xs text-text-secondary">
        <div className="cluster justify-between gap-sm">
          <dt className="text-text">Account ID</dt>
          <dd className="m-0 font-mono text-label-sm">
            {shortIdentifier(status.account?.facetsAccountId)}
          </dd>
        </div>
      </dl>
    </details>
  </>
);

const shortIdentifier = (value: string | null | undefined): string => {
  if (!value) {
    return "Unavailable";
  }
  if (value.length <= 12) {
    return value;
  }

  return `${value.slice(0, 6)}...${value.slice(-4)}`;
};
