import type { BackendCommandDto, DeviceRetirementReasonDto } from "@facets/contracts";
import { useId, useRef, useState } from "react";
import { deviceRetiredNoticeCopy, startOverCopy } from "../../../features/account-settings";
import { BusyButton } from "../../../ui/BusyButton";
import { ModalDialog } from "../../../ui/ModalDialog";

const buttonClassName =
  "justify-self-start rounded-control border border-border-muted bg-surface px-sm py-xs font-bold text-text hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring";

export const DeviceRetiredNotice = ({
  reason,
  onStartOver,
}: {
  reason: DeviceRetirementReasonDto | null;
  onStartOver?: () => Promise<BackendCommandDto>;
}) => {
  const titleId = useId();
  const descriptionId = useId();
  const cancelRef = useRef<HTMLButtonElement | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [starting, setStarting] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const copy = reason ? deviceRetiredNoticeCopy[reason] : undefined;
  if (!copy) {
    return null;
  }
  const startOver = async () => {
    setStarting(true);
    setFailure(null);
    const command = await onStartOver?.().catch(() => null);
    if (command?.status !== "applied") {
      setFailure(startOverCopy.failed);
    }
    setStarting(false);
  };
  return (
    <div className="grid gap-xs rounded-md border border-border-muted bg-surface-low p-md text-text">
      <p role="status" data-retirement-reason={reason} className="m-0">
        {copy}
      </p>
      {onStartOver ? (
        <button type="button" className={buttonClassName} onClick={() => setConfirming(true)}>
          {startOverCopy.action}
        </button>
      ) : null}
      {confirming ? (
        <ModalDialog
          labelledBy={titleId}
          describedBy={descriptionId}
          initialFocusRef={cancelRef}
          onDismiss={() => setConfirming(false)}
          canDismiss={!starting}
          busy={starting}
          restoreFocusOnClose
          size="compact"
          tone="danger"
        >
          <h2 id={titleId} className="m-0 font-serif text-heading-3 tracking-heading">
            {startOverCopy.title}
          </h2>
          <p id={descriptionId} className="m-0 text-body-sm text-text">
            {startOverCopy.body}
          </p>
          {failure ? (
            <p className="m-0 text-label-sm text-danger" role="alert">
              {failure}
            </p>
          ) : null}
          <div className="flex flex-wrap justify-end gap-xs">
            <button
              ref={cancelRef}
              type="button"
              disabled={starting}
              onClick={() => setConfirming(false)}
              className={buttonClassName}
            >
              {startOverCopy.cancel}
            </button>
            <BusyButton
              type="button"
              busy={starting}
              onClick={() => void startOver()}
              className="rounded-control border border-danger/35 bg-surface px-sm py-xs font-bold text-danger hover:bg-(--color-row-hover) disabled:cursor-not-allowed disabled:opacity-70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            >
              {starting ? startOverCopy.starting : startOverCopy.confirm}
            </BusyButton>
          </div>
        </ModalDialog>
      ) : null}
    </div>
  );
};
