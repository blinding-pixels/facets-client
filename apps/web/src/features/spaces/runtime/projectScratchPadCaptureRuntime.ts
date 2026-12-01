import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CaptureSubmitResponseDto } from "@facets/contracts";
import { captureSubmitFailure, unconfirmedCaptureShellFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import type { SpaceDraft } from "../../shared-surfaces";
import type {
  ProjectScratchPadCaptureRuntime,
  ProjectScratchPadCaptureScope
} from "../types";

interface ProjectScratchPadCaptureProject {
  name: string;
  sourceProjectId: string;
}

export type SubmitProjectScratchPadCapture = (
  text: string,
  draft: { kind: "thought"; text: string },
  scope: ProjectScratchPadCaptureScope
) => Promise<CaptureSubmitResponseDto>;

interface UseProjectScratchPadCaptureRuntimeOptions {
  activeProject: ProjectScratchPadCaptureProject | null;
  drafts: Map<string, SpaceDraft> | null;
  reportStatus: (message: string) => void;
  spaceId: string;
  submitCapture: SubmitProjectScratchPadCapture;
}

export const useProjectScratchPadCaptureRuntime = ({
  activeProject,
  drafts,
  reportStatus,
  spaceId,
  submitCapture
}: UseProjectScratchPadCaptureRuntimeOptions): ProjectScratchPadCaptureRuntime => {
  const mountedRef = useRef(true);
  const report = useFailureReport();
  const [draftVersion, setDraftVersion] = useState(0);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [failureMessage, setFailureMessage] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    setStatusMessage(null);
    setFailureMessage(null);
  }, [activeProject?.sourceProjectId, spaceId]);

  const scope = useMemo<ProjectScratchPadCaptureScope | null>(
    () =>
      activeProject && drafts
        ? {
            kind: "project",
            label: activeProject.name,
            spaceId,
            projectId: activeProject.sourceProjectId
          }
        : null,
    [activeProject, drafts, spaceId]
  );
  const draftKey = scope?.projectId ?? null;
  const draft = useMemo(
    () => (drafts && draftKey ? drafts.get(draftKey)?.text ?? "" : ""),
    [drafts, draftKey, draftVersion]
  );

  const updateDraft = useCallback(
    (value: string) => {
      if (!drafts || !draftKey) {
        return;
      }
      drafts.set(draftKey, { text: value, revision: (drafts.get(draftKey)?.revision ?? 0) + 1 });
      setStatusMessage(null);
      setFailureMessage(null);
      setDraftVersion((current) => current + 1);
    },
    [drafts, draftKey]
  );

  const submit = useCallback(async (): Promise<"saved" | "unavailable"> => {
    if (!scope || !drafts || !draftKey) {
      setFailureMessage(report(unconfirmedCaptureShellFailure("capture")));
      return "unavailable";
    }

    const submittedDraft = drafts.get(draftKey)?.text ?? "";
    const submittedRevision = drafts.get(draftKey)?.revision ?? 0;
    const trimmedDraft = submittedDraft.trim();
    if (!trimmedDraft || isSaving) {
      return "unavailable";
    }

    setIsSaving(true);
    setStatusMessage(null);
    setFailureMessage(null);
    try {
      const response = await submitCapture(trimmedDraft, { kind: "thought", text: trimmedDraft }, scope);
      if (response.status !== "applied") {
        setFailureMessage(report(captureSubmitFailure(response.unavailableReason)));
        return "unavailable";
      }

      const current = drafts.get(draftKey);
      const currentDraft = current?.text ?? "";
      const editedSinceSave = (current?.revision ?? 0) !== submittedRevision;
      const unsavedRemainder = !editedSinceSave
        ? ""
        : currentDraft.startsWith(submittedDraft) && currentDraft.length > submittedDraft.length
          ? currentDraft.slice(submittedDraft.length)
          : currentDraft;
      if (current) {
        drafts.set(draftKey, { text: unsavedRemainder, revision: current.revision + 1 });
      }
      setDraftVersion((current) => current + 1);
      const message = response.message || "Saved to Scratch Pad.";
      setStatusMessage(message);
      setFailureMessage(null);
      reportStatus(message);
      return "saved";
    } catch {
      setFailureMessage(report(unconfirmedCaptureShellFailure("capture")));
      return "unavailable";
    } finally {
      if (mountedRef.current) {
        setIsSaving(false);
      }
    }
  }, [draftKey, drafts, isSaving, reportStatus, scope, submitCapture, report]);

  return useMemo<ProjectScratchPadCaptureRuntime>(
    () => ({
      draft,
      failureMessage,
      isSaving,
      isTriggerDisabled: scope === null,
      projectName: activeProject?.name ?? "Project unavailable",
      scope,
      statusMessage,
      submit,
      textareaLabel: `${activeProject?.name ?? "Project"} Scratch Pad capture`,
      triggerUnavailableReason: scope
        ? null
        : "Scratch Pad is unavailable until an active Project is resolved.",
      updateDraft
    }),
    [activeProject?.name, draft, failureMessage, isSaving, scope, statusMessage, submit, updateDraft]
  );
};
