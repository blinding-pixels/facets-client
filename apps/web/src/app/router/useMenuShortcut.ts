import { useEffect, useRef } from "react";
import type { MenuShortcut } from "@facets/contracts";
import { usePlatform } from "../../platform/context";

const isModalDialogOpen = (): boolean =>
  document.querySelector('[role="dialog"][aria-modal="true"]') !== null;

export const useMenuShortcut = (shortcut: MenuShortcut, onShortcut: () => void) => {
  const { shellAdapter } = usePlatform();
  const onShortcutRef = useRef(onShortcut);
  useEffect(() => {
    onShortcutRef.current = onShortcut;
  });

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => undefined;
    void shellAdapter
      .subscribeMenuShortcut?.((sent) => {
        if (sent === shortcut && !isModalDialogOpen()) onShortcutRef.current();
      })
      .then((cleanup) => {
        if (disposed) cleanup();
        else unsubscribe = cleanup;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [shellAdapter, shortcut]);
};
