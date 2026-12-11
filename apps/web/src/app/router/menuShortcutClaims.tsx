import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import type { MenuShortcut } from "@facets/contracts";

interface MenuShortcutClaims {
  claimed: readonly MenuShortcut[];
  claim: (claim: symbol, shortcuts: readonly MenuShortcut[] | null) => void;
}

const MenuShortcutClaimsContext = createContext<MenuShortcutClaims>({ claimed: [], claim: () => undefined });

export const MenuShortcutClaimsProvider = ({ children }: { children: ReactNode }) => {
  const [claims, setClaims] = useState<ReadonlyMap<symbol, readonly MenuShortcut[]>>(new Map());
  const claim = useCallback((key: symbol, shortcuts: readonly MenuShortcut[] | null) => {
    setClaims((current) => {
      const next = new Map(current);
      if (shortcuts) next.set(key, shortcuts);
      else next.delete(key);
      return next;
    });
  }, []);
  const value = useMemo(
    () => ({ claimed: [...new Set([...claims.values()].flat())], claim }),
    [claims, claim]
  );
  return <MenuShortcutClaimsContext.Provider value={value}>{children}</MenuShortcutClaimsContext.Provider>;
};

export const useClaimMenuShortcuts = (shortcuts: readonly MenuShortcut[]) => {
  const { claim } = useContext(MenuShortcutClaimsContext);
  const [key] = useState(() => Symbol("menu-shortcut-claim"));
  const joined = shortcuts.join(" ");
  useEffect(() => {
    if (!joined) return;
    claim(key, joined.split(" ") as MenuShortcut[]);
    return () => claim(key, null);
  }, [claim, joined, key]);
};

export const useClaimedMenuShortcuts = (): readonly MenuShortcut[] => useContext(MenuShortcutClaimsContext).claimed;
