import type { DeviceRetirementReasonDto } from "@facets/contracts";
import { deviceRetiredNoticeCopy } from "../../../features/account-settings";

export const DeviceRetiredNotice = ({ reason }: { reason: DeviceRetirementReasonDto | null }) => {
  const copy = reason ? deviceRetiredNoticeCopy[reason] : undefined;
  if (!copy) {
    return null;
  }
  return (
    <p
      role="status"
      data-retirement-reason={reason}
      className="m-0 rounded-md border border-border-muted bg-surface-low p-md text-text"
    >
      {copy}
    </p>
  );
};
