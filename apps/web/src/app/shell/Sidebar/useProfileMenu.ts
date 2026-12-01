import { useCallback, useEffect, useRef, useState } from "react";
import type { BackendCommandDto } from "../../../platform/runtime";
import { profileLockFailure } from "../../../platform/failures";
import { useFailureReport } from "../../../ui/error-slip";
import { focusNextFrame } from "../../../ui/deferredFocus";

interface UseProfileMenuOptions {
  lock: () => Promise<BackendCommandDto>;
}

export const useProfileMenu = ({ lock }: UseProfileMenuOptions) => {
  const report = useFailureReport();
  const [isOpen, setIsOpen] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [isLockPending, setIsLockPending] = useState(false);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const lockButtonRef = useRef<HTMLButtonElement | null>(null);
  const shouldFocusMenuOnOpenRef = useRef(false);

  const closeMenu = useCallback((options: { restoreFocus?: boolean } = {}) => {
    setIsOpen(false);
    if (options.restoreFocus ?? true) {
      focusNextFrame(() => triggerRef.current);
    }
  }, []);

  const openMenu = useCallback((options: { focusMenu?: boolean } = {}) => {
    shouldFocusMenuOnOpenRef.current = options.focusMenu ?? true;
    setIsOpen(true);
  }, []);

  const toggleMenu = useCallback(() => {
    setIsOpen((current) => {
      shouldFocusMenuOnOpenRef.current = !current;
      return !current;
    });
  }, []);

  useEffect(() => {
    if (!isOpen || !shouldFocusMenuOnOpenRef.current) {
      return;
    }
    shouldFocusMenuOnOpenRef.current = false;
    focusNextFrame(() => menuHeadingRef.current, triggerRef.current);
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) {
      return undefined;
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      event.preventDefault();
      setStatusMessage("Profile menu closed.");
      closeMenu();
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [closeMenu, isOpen]);

  const runLock = useCallback(async (): Promise<void> => {
    if (isLockPending) {
      return;
    }

    setIsLockPending(true);
    try {
      const response = await lock();
      if (response.status !== "applied" || response.backend.state !== "locked") {
        setStatusMessage(report(profileLockFailure(response.unavailableReason), {
          retry: { label: "Try again", run: () => { void runLock(); } },
        }));
        return;
      }
      setStatusMessage("Facets locked.");
      closeMenu();
    } catch {
      setStatusMessage(report(profileLockFailure(), {
        retry: { label: "Try again", run: () => { void runLock(); } },
      }));
    } finally {
      setIsLockPending(false);
    }
  }, [closeMenu, isLockPending, lock, report]);

  return {
    closeMenu,
    isLockPending,
    isOpen,
    lockButtonRef,
    menuHeadingRef,
    openMenu,
    runLock,
    statusMessage,
    toggleMenu,
    triggerRef,
  };
};
