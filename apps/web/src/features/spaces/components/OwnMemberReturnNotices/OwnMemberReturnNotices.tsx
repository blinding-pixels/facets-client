import type { OwnMemberReturnNoticesViewModel } from "../../types";

interface OwnMemberReturnNoticesProps {
  notices: OwnMemberReturnNoticesViewModel;
}

export const OwnMemberReturnNotices = ({ notices }: OwnMemberReturnNoticesProps) =>
  notices.unavailable.length > 0 ? (
    <div className="grid gap-sm">
      {notices.unavailable.map((notice) => (
        <p
          key={notice.requestId}
          role="status"
          aria-live="polite"
          className="m-0 rounded-control border border-border-muted bg-surface-container p-sm text-text-secondary"
        >
          {notice.message}
        </p>
      ))}
    </div>
  ) : null;
