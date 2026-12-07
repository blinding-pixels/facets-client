import { createContext, useContext, useMemo, useState, type Dispatch, type ReactNode, type SetStateAction } from "react";
import type { CaptureEditableDraftDto } from "@facets/contracts";

export type CaptureKind = CaptureEditableDraftDto["kind"];

interface CaptureDraft {
  text: string;
  setText: Dispatch<SetStateAction<string>>;
  kind: CaptureKind | null;
  pickKind: (kind: CaptureKind | null) => void;
}

const CaptureDraftContext = createContext<CaptureDraft | null>(null);

export const focusCaptureInput = (): void =>
  document.querySelector<HTMLElement>("[data-shell-capture-input='true']")?.focus();

export const CaptureDraftProvider = ({ children }: { children: ReactNode }) => {
  const [text, setText] = useState("");
  const [kind, pickKind] = useState<CaptureKind | null>(null);
  const draft = useMemo(() => ({ text, setText, kind, pickKind }), [text, kind]);
  return <CaptureDraftContext.Provider value={draft}>{children}</CaptureDraftContext.Provider>;
};

export const useCaptureDraft = (): CaptureDraft => {
  const draft = useContext(CaptureDraftContext);
  if (!draft) {
    throw new Error("CaptureDraftProvider is required.");
  }
  return draft;
};

export const useStartCapture = (): ((kind: CaptureKind) => void) => {
  const { pickKind } = useCaptureDraft();
  return (kind) => {
    pickKind(kind);
    focusCaptureInput();
  };
};
