import { useEffect, useState, type ReactNode } from "react";
import { usePlatform } from "../../platform/context";
import { LegalNoticesDialog } from "./LegalNoticesDialog";

export const LegalNoticeProvider = ({ children }: { children: ReactNode }) => {
  const { shellAdapter } = usePlatform();
  const [isOpen, setIsOpen] = useState(false);

  useEffect(() => {
    if (!shellAdapter.subscribeOpenLegalNotices) {
      return undefined;
    }

    let disposed = false;
    let unsubscribe: () => void = () => undefined;

    void shellAdapter
      .subscribeOpenLegalNotices(() => {
        setIsOpen(true);
      })
      .then((cleanup) => {
        if (disposed) {
          cleanup();
        } else {
          unsubscribe = cleanup;
        }
      })
      .catch(() => {
      });

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [shellAdapter]);

  return (
    <>
      {children}
      {isOpen ? <LegalNoticesDialog onClose={() => setIsOpen(false)} /> : null}
    </>
  );
};
