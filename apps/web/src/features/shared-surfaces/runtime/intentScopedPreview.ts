import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { CaptureSurfaceScopeDto } from "@facets/contracts";
import { capturePreviewQueryKeys } from "../queryKeys";
import type {
  SharedSurfaceCapturePreview,
  SharedSurfaceContextBase,
  SharedSurfaceTargetOption
} from "../types";
import {
  captureScopeForTarget,
  mapCapturePreviewToIntentFields,
  previewSourceTextForIntent,
  type PreviewFieldsByIntent,
  type SharedSurfaceCaptureIntent
} from "./intentPreviewMapping";

interface UseIntentScopedCapturePreviewOptions<TIntent extends SharedSurfaceCaptureIntent> {
  context: SharedSurfaceContextBase;
  debounceMs?: number;
  intent: TIntent;
  onPreviewFields: (fields: PreviewFieldsByIntent[TIntent]) => void;
  previewCapture?: SharedSurfaceCapturePreview;
  defaultTargetId: string;
  targets: SharedSurfaceTargetOption[];
}

export interface IntentScopedCapturePreviewState {
  isPreviewing: boolean;
  message: string;
  reset: () => void;
  scope: CaptureSurfaceScopeDto;
  sourceText: string;
  status: "idle" | "previewing" | "ready" | "unavailable" | "warning";
  targetId: string;
  warnings: string[];
  pickTarget: (targetId: string) => void;
  setSourceText: (value: string) => void;
}

export const useIntentScopedCapturePreview = <TIntent extends SharedSurfaceCaptureIntent>({
  context,
  debounceMs = 180,
  intent,
  onPreviewFields,
  previewCapture,
  defaultTargetId,
  targets
}: UseIntentScopedCapturePreviewOptions<TIntent>): IntentScopedCapturePreviewState => {
  const [sourceText, setSourceText] = useState("");
  const [picked, pickTarget] = useState<string | null>(null);
  const targetId = picked !== null && targets.some((target) => target.id === picked) ? picked : defaultTargetId;
  const [debouncedSourceText, setDebouncedSourceText] = useState("");
  const onPreviewFieldsRef = useRef(onPreviewFields);
  const lastAppliedKeyRef = useRef<string | null>(null);
  const queryClient = useQueryClient();
  const scope = useMemo(
    () => captureScopeForTarget(context, targets.find((target) => target.id === targetId)),
    [context, targetId, targets]
  );
  const trimmed = sourceText.trim();
  const scopeKey = JSON.stringify(scope);

  useEffect(() => {
    if (!trimmed) {
      setDebouncedSourceText("");
      return;
    }

    const timer = window.setTimeout(() => {
      setDebouncedSourceText(trimmed);
    }, debounceMs);

    return () => window.clearTimeout(timer);
  }, [debounceMs, scopeKey, trimmed]);

  useEffect(() => {
    onPreviewFieldsRef.current = onPreviewFields;
  }, [onPreviewFields]);

  const previewSourceText = previewSourceTextForIntent(intent, debouncedSourceText);
  const queryKey = previewCapture && debouncedSourceText
    ? capturePreviewQueryKeys.preview({ intent, scope, sourceText: previewSourceText })
    : capturePreviewQueryKeys.inactive;
  const previewQuery = useQuery({
    enabled: Boolean(previewCapture && debouncedSourceText),
    gcTime: 0,
    queryFn: () => {
      if (!previewCapture) {
        throw new Error("Capture preview is unavailable.");
      }
      return previewCapture(previewSourceText, scope);
    },
    queryKey,
    staleTime: 0,
  });
  const mapping = useMemo(
    () => previewQuery.data
      ? mapCapturePreviewToIntentFields(intent, previewQuery.data)
      : null,
    [intent, previewQuery.data],
  );
  const appliedKey = JSON.stringify(queryKey);

  useEffect(() => {
    if (mapping?.kind !== "applied" || lastAppliedKeyRef.current === appliedKey) {
      return;
    }
    lastAppliedKeyRef.current = appliedKey;
    onPreviewFieldsRef.current(mapping.fields as PreviewFieldsByIntent[TIntent]);
  }, [appliedKey, mapping]);

  const status: IntentScopedCapturePreviewState["status"] = !trimmed
    ? "idle"
    : !previewCapture || previewQuery.isError
      ? "unavailable"
      : trimmed !== debouncedSourceText || previewQuery.isFetching
        ? "previewing"
        : mapping?.kind === "applied"
          ? "ready"
          : mapping?.kind ?? "previewing";
  const unavailableMessage = "Capture preview is unavailable. Manual entry still works.";

  return {
    isPreviewing: status === "previewing",
    message: status === "idle"
      ? ""
      : status === "previewing"
        ? "Previewing capture."
        : status === "unavailable"
          ? unavailableMessage
        : mapping?.message ?? "",
    reset: () => {
      queryClient.removeQueries({ exact: true, queryKey });
      lastAppliedKeyRef.current = null;
      setSourceText("");
      setDebouncedSourceText("");
    },
    scope,
    sourceText,
    status,
    targetId,
    warnings: mapping?.warnings ?? [],
    pickTarget,
    setSourceText
  };
};
