import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";

interface LiveAnnouncerContextValue {
  announceAssertive: (message: string) => void;
  announcePolite: (message: string) => void;
}

const LiveAnnouncerContext = createContext<LiveAnnouncerContextValue | null>(null);

const useAnnouncementState = () => {
  const [message, setMessage] = useState("");
  const timeoutRef = useRef<number | null>(null);
  const announce = useCallback((nextMessage: string) => {
    if (timeoutRef.current !== null) {
      window.clearTimeout(timeoutRef.current);
    }
    setMessage("");
    timeoutRef.current = window.setTimeout(() => {
      setMessage(nextMessage);
      timeoutRef.current = null;
    }, 10);
  }, []);
  useEffect(
    () => () => {
      if (timeoutRef.current !== null) {
        window.clearTimeout(timeoutRef.current);
      }
    },
    [],
  );
  return { announce, message };
};

export const LiveAnnouncerProvider = ({ children }: { children: ReactNode }) => {
  const polite = useAnnouncementState();
  const assertive = useAnnouncementState();
  const value = useMemo<LiveAnnouncerContextValue>(
    () => ({ announceAssertive: assertive.announce, announcePolite: polite.announce }),
    [assertive.announce, polite.announce],
  );
  return (
    <LiveAnnouncerContext.Provider value={value}>
      {children}
      <div className="sr-only" aria-live="polite" aria-atomic="true">{polite.message}</div>
      <div className="sr-only" aria-live="assertive" aria-atomic="true">{assertive.message}</div>
    </LiveAnnouncerContext.Provider>
  );
};

export const useLiveAnnouncer = (): LiveAnnouncerContextValue => {
  const context = useContext(LiveAnnouncerContext);
  if (!context) {
    throw new Error("LiveAnnouncerProvider is required.");
  }
  return context;
};
