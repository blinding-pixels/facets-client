import { createContext, useContext, useEffect } from "react";

export interface SidebarFocus {
  key: string;
  shown: boolean;
}

export const SidebarContext = createContext<{ hidden: boolean; setFocus: (focus: SidebarFocus | null) => void }>({
  hidden: false,
  setFocus: () => undefined
});

export const useSidebarFocus = (key: string | null): boolean => {
  const { hidden, setFocus } = useContext(SidebarContext);
  useEffect(() => {
    if (!key) return;
    setFocus({ key, shown: false });
    return () => setFocus(null);
  }, [key, setFocus]);
  return key !== null && hidden;
};
