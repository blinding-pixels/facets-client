import { useEffect, useId, useRef, useState } from "react";
import { ProjectScratchPadAction } from "../ProjectScratchPadAction";
import { ProjectScratchPadCaptureDialog } from "../ProjectScratchPadCaptureDialog";
import type { ProjectScratchPadCaptureRuntime } from "../../types";
import { focusNextFrame } from "../../../../ui/deferredFocus";

interface ProjectScratchPadCaptureProps {
  activeProjectId: string | null;
  runtime: ProjectScratchPadCaptureRuntime;
  spaceId: string;
}

export const ProjectScratchPadCapture = ({
  activeProjectId,
  runtime,
  spaceId
}: ProjectScratchPadCaptureProps) => {
  const dialogId = useId();
  const actionRef = useRef<HTMLButtonElement | null>(null);
  const routeKeyRef = useRef<string | null>(null);
  const [isOpen, setIsOpen] = useState(false);

  useEffect(() => {
    const routeKey = `${spaceId}:${activeProjectId ?? "project-unavailable"}`;
    if (routeKeyRef.current === null) {
      routeKeyRef.current = routeKey;
      return;
    }
    if (routeKeyRef.current !== routeKey) {
      routeKeyRef.current = routeKey;
      setIsOpen(false);
    }
  }, [activeProjectId, spaceId]);

  const closeDialog = (): void => {
    setIsOpen(false);
    focusNextFrame(() => actionRef.current);
  };

  return (
    <>
      <section className="grid gap-xs" aria-labelledby="project-local-actions-heading">
        <h2 id="project-local-actions-heading" className="sr-only">
          Project actions
        </h2>
        <div className="flex flex-wrap items-center gap-xs">
          <ProjectScratchPadAction
            ref={actionRef}
            controlsId={dialogId}
            disabled={runtime.isTriggerDisabled}
            unavailableReason={runtime.triggerUnavailableReason}
            onOpen={() => setIsOpen(true)}
          />
        </div>
        <p id="project-scratch-pad-action-status" className="sr-only">
          {runtime.triggerUnavailableReason ?? ""}
        </p>
      </section>
      {isOpen ? (
        <ProjectScratchPadCaptureDialog dialogId={dialogId} onClose={closeDialog} runtime={runtime} />
      ) : null}
    </>
  );
};
