import { useCallback } from "react";
import type { FailureFix, FailureMeaning } from "../../platform/failures";
import type { ErrorSlipAction } from "./errorSlip";
import { useErrorSlip } from "./ErrorSlipProvider";
import { facetsSounds } from "../sounds/facetsSounds";

export type FailureFixActions = Partial<Record<FailureFix, ErrorSlipAction>>;

export type ReportFailure = (failure: FailureMeaning, fixes?: FailureFixActions) => string | null;

export const useFailureReport = (source: "action" | "background" = "action"): ReportFailure => {
  const showErrorSlip = useErrorSlip();
  return useCallback<ReportFailure>(
    (failure, fixes = {}) => {
      if (failure.disposition === "wait" || (source === "background" && failure.disposition === "none")) {
        return failure.words;
      }
      if (source === "action") facetsSounds.play("error");
      showErrorSlip({
        words: failure.words,
        action: failure.disposition === "act" && failure.fix ? fixes[failure.fix] : undefined,
      });
      return null;
    },
    [showErrorSlip, source]
  );
};
