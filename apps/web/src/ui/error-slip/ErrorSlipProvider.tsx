import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";
import { useLiveAnnouncer } from "../LiveAnnouncer";
import { ErrorSlipBar } from "./ErrorSlipBar";
import type { ErrorSlip, ShownErrorSlip } from "./errorSlip";

type ShowErrorSlip = (slip: ErrorSlip) => void;

type RegisterErrorSlipHost = (host: HTMLElement) => () => void;

const ErrorSlipContext = createContext<ShowErrorSlip | null>(null);
const ErrorSlipHostContext = createContext<RegisterErrorSlipHost | null>(null);

const focusedElement = (): HTMLElement | null =>
  document.activeElement instanceof HTMLElement && document.activeElement !== document.body
    ? document.activeElement
    : null;

export const ErrorSlipProvider = ({ children }: { children: ReactNode }) => {
  const { announceAssertive } = useLiveAnnouncer();
  const nextId = useRef(0);
  const barRef = useRef<HTMLElement | null>(null);
  const [slips, setSlips] = useState<ShownErrorSlip[]>([]);
  const [foldingId, setFoldingId] = useState<number | null>(null);
  const foldingIdRef = useRef<number | null>(null);
  const [hosts, setHosts] = useState<HTMLElement[]>([]);
  const current = slips[0] ?? null;
  const host = hosts.at(-1) ?? null;

  const registerHost = useCallback<RegisterErrorSlipHost>((element) => {
    setHosts((registered) => [...registered.filter((entry) => entry !== element), element]);
    return () => setHosts((registered) => registered.filter((entry) => entry !== element));
  }, []);

  const showErrorSlip = useCallback<ShowErrorSlip>((slip) => {
    setSlips((shown) => {
      const open = shown.filter((entry) => entry.id !== foldingIdRef.current);
      if (open.some((entry) => entry.slip.words === slip.words)) {
        return shown;
      }
      const opener = focusedElement();
      const returnFocusTo =
        opener && barRef.current?.contains(opener) ? shown[0]?.returnFocusTo ?? null : opener;
      nextId.current += 1;
      return [...shown, { id: nextId.current, slip, returnFocusTo }];
    });
  }, []);

  const currentId = current?.id;
  const currentWords = current?.slip.words;
  useEffect(() => {
    if (currentId !== undefined && currentWords) {
      announceAssertive(currentWords);
    }
  }, [announceAssertive, currentId, currentWords]);

  const fold = useCallback(
    (shown: ShownErrorSlip, then?: () => void) => {
      if (barRef.current?.contains(document.activeElement)) {
        const returnTo = shown.returnFocusTo?.isConnected ? shown.returnFocusTo : host;
        returnTo?.focus();
      }
      foldingIdRef.current = shown.id;
      setFoldingId(shown.id);
      then?.();
    },
    [host]
  );

  const folded = useCallback((id: number) => {
    if (foldingIdRef.current === id) {
      foldingIdRef.current = null;
    }
    setSlips((entries) => entries.filter((entry) => entry.id !== id));
    setFoldingId((folding) => (folding === id ? null : folding));
  }, []);

  const bar = current ? (
    <ErrorSlipBar
      key={current.id}
      ref={barRef}
      slip={current.slip}
      folding={foldingId === current.id}
      onAction={(run) => fold(current, run)}
      onDismiss={() => fold(current)}
      onFolded={() => folded(current.id)}
    />
  ) : null;

  return (
    <ErrorSlipContext.Provider value={showErrorSlip}>
      <ErrorSlipHostContext.Provider value={registerHost}>
        {children}
        {host && bar ? createPortal(bar, host) : bar}
      </ErrorSlipHostContext.Provider>
    </ErrorSlipContext.Provider>
  );
};

export const useErrorSlip = (): ShowErrorSlip => {
  const showErrorSlip = useContext(ErrorSlipContext);
  if (!showErrorSlip) {
    throw new Error("ErrorSlipProvider is required.");
  }
  return showErrorSlip;
};

export const useErrorSlipHost = (hostRef: RefObject<HTMLElement | null>): void => {
  const registerHost = useContext(ErrorSlipHostContext);
  useLayoutEffect(() => {
    const element = hostRef.current;
    if (!registerHost || !element) {
      return;
    }
    return registerHost(element);
  }, [hostRef, registerHost]);
};
