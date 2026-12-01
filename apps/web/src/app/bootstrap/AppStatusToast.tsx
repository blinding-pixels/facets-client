import { useEffect, useRef, useState } from "react";
import { usePlatform } from "../../platform/context";

const TOAST_DISMISS_MS = 6000;

export const AppStatusToast = () => {
  const { shellAdapter } = usePlatform();
  const nextMessageId = useRef(0);
  const [messages, setMessages] = useState<Array<{ id: number; text: string }>>([]);
  const message = messages[0] ?? null;

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => undefined;

    void shellAdapter
      .subscribeAppStatusToast((event) => {
        if (disposed) {
          return;
        }
        const nextMessage = event.message.trim();
        if (!nextMessage) {
          return;
        }
        nextMessageId.current += 1;
        const queuedMessage = { id: nextMessageId.current, text: nextMessage };
        setMessages((current) => [...current, queuedMessage]);
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }
        unsubscribe = nextUnsubscribe;
      })
      .catch(() => {
        if (!disposed) {
          setMessages([]);
        }
      });

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [shellAdapter]);

  useEffect(() => {
    if (!message) {
      return;
    }
    const timeoutId = window.setTimeout(() => {
      setMessages((current) => current.slice(1));
    }, TOAST_DISMISS_MS);
    return () => window.clearTimeout(timeoutId);
  }, [message?.id]);

  return (
    <div
      role="status"
      aria-live="polite"
      aria-atomic="true"
      className={
        message
          ? "fixed right-lg top-lg z-50 max-w-[28rem] rounded-panel border border-border-muted bg-surface-highest px-md py-sm text-body-sm text-text shadow-soft"
          : "sr-only"
      }
    >
      {message ? <span key={message.id}>{message.text}</span> : null}
    </div>
  );
};
