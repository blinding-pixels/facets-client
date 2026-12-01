import { createContext, useContext, useState, type Dispatch, type ReactNode, type SetStateAction } from "react";

type CaptureDraft = readonly [string, Dispatch<SetStateAction<string>>];

const CaptureDraftContext = createContext<CaptureDraft | null>(null);

export const CaptureDraftProvider = ({ children }: { children: ReactNode }) => {
  const draft = useState("");
  return <CaptureDraftContext.Provider value={draft}>{children}</CaptureDraftContext.Provider>;
};

export const useCaptureDraft = (): CaptureDraft => {
  const draft = useContext(CaptureDraftContext);
  if (!draft) {
    throw new Error("CaptureDraftProvider is required.");
  }
  return draft;
};
