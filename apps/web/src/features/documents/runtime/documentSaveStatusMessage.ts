import { useSyncExternalStore } from "react";
import type { OpaqueYdocPersistenceStatus } from "../../../platform/runtime/yjs/opaqueYdocPersistence";

export const DOCUMENT_SAVE_UNCONFIRMED_AFTER_MS = 1_000;

export const DOCUMENT_SAVE_CONFIRMED_MESSAGE = "Document changes saved.";

export interface DocumentSaveStatusMessages {
  message: () => string | null;
  subscribe: (listener: () => void) => () => void;
}

const saveStatusMessage = (status: OpaqueYdocPersistenceStatus, pendingOutlivedGrace: boolean): string | null => {
  if (status.kind === "denied") {
    return "Changes can't be saved in this document.";
  }

  if (status.kind === "failed") {
    return "Couldn't save yet. Retrying…";
  }

  if (status.kind === "pending" && pendingOutlivedGrace) {
    return "Saving…";
  }

  return null;
};

export const createDocumentSaveStatusMessages = (
  initialStatus: OpaqueYdocPersistenceStatus = { kind: "confirmed" }
): DocumentSaveStatusMessages & {
  update: (status: OpaqueYdocPersistenceStatus) => void;
  dispose: () => void;
} => {
  const listeners = new Set<() => void>();
  let status = initialStatus;
  let pendingOutlivedGrace = false;
  let graceTimer: ReturnType<typeof setTimeout> | null = null;
  let message: string | null = null;

  const publish = () => {
    const next = saveStatusMessage(status, pendingOutlivedGrace);
    if (next === message) {
      return;
    }
    message = next;
    listeners.forEach((listener) => listener());
  };
  const clearGrace = () => {
    if (graceTimer !== null) {
      clearTimeout(graceTimer);
      graceTimer = null;
    }
  };
  const update = (next: OpaqueYdocPersistenceStatus) => {
    status = next;
    if (next.kind !== "pending") {
      clearGrace();
      pendingOutlivedGrace = false;
    } else if (graceTimer === null && !pendingOutlivedGrace) {
      graceTimer = setTimeout(() => {
        graceTimer = null;
        pendingOutlivedGrace = true;
        publish();
      }, DOCUMENT_SAVE_UNCONFIRMED_AFTER_MS);
    }
    publish();
  };
  update(initialStatus);

  return {
    message: () => message,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    update,
    dispose: clearGrace
  };
};

export const useDocumentSaveStatusMessage = (messages: DocumentSaveStatusMessages): string | null =>
  useSyncExternalStore(messages.subscribe, messages.message);
