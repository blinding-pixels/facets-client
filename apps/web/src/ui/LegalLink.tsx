import type { LegalPageKindDto } from "@facets/contracts";
import { useContext, type ReactNode } from "react";
import { PlatformContext } from "../platform/context";

const LEGAL_PAGE_URLS: Record<LegalPageKindDto, string> = {
  privacy: "https://getfacets.app/privacy",
  terms: "https://getfacets.app/terms",
  refunds: "https://getfacets.app/refunds",
};

interface LegalLinkProps {
  page: LegalPageKindDto;
  children: ReactNode;
  className?: string;
}

export const LegalLink = ({ page, children, className }: LegalLinkProps) => {
  const platform = useContext(PlatformContext);
  const openLegalPage = platform?.shellAdapter.openLegalPage;

  return (
    <a
      href={LEGAL_PAGE_URLS[page]}
      target="_blank"
      rel="noopener noreferrer"
      className={
        className ??
        "underline text-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
      }
      onClick={(event) => {
        if (!openLegalPage) {
          return;
        }
        event.preventDefault();
        void openLegalPage(page);
      }}
    >
      {children}
    </a>
  );
};
