import { useEffect, useState } from "react";
import type { FeedbackKindDto } from "@facets/contracts/generated/command-registry";
import { usePlatform } from "../../platform/context";
import { FeedbackDialog } from "./FeedbackDialog";

export const FeedbackDialogs = () => {
  const { feedbackAdapter } = usePlatform();
  const [kind, setKind] = useState<FeedbackKindDto | null>(null);
  useEffect(() => {
    if (!feedbackAdapter) return;
    let disposed = false;
    let unsubscribe = () => undefined as void;
    void feedbackAdapter.subscribeOpen((next) => { if (!disposed) setKind((current) => current ?? next); })
      .then((cleanup) => { if (disposed) cleanup(); else unsubscribe = cleanup; })
      .catch(() => undefined);
    return () => { disposed = true; unsubscribe(); };
  }, [feedbackAdapter]);
  return kind && feedbackAdapter ? <FeedbackDialog key={kind} kind={kind}
    onClose={() => setKind(null)} prepareProblemReport={feedbackAdapter.prepareProblemReport}
    sendReport={feedbackAdapter.sendReport} /> : null;
};
