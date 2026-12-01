import { HOME_SHELL_SECTIONS, type ShellSectionId } from "@facets/contracts";

export type HomeOverlayId = "thoughts";

const homeSectionIds = new Set<ShellSectionId>(HOME_SHELL_SECTIONS.map((section) => section.id));

export const parseHomeSectionId = (value: string | null): ShellSectionId => {
  if (value && homeSectionIds.has(value as ShellSectionId)) {
    return value as ShellSectionId;
  }

  return "hub";
};

export const parseHomeOverlayId = (value: string | null): HomeOverlayId | null =>
  value === "thoughts" ? value : null;

export const rewriteHomeRouteSearchParams = (
  _current: URLSearchParams,
  options: {
    itemId?: string | null;
    overlay: HomeOverlayId | null;
    section: ShellSectionId;
  }
): URLSearchParams => {
  const next = new URLSearchParams();

  if (options.section === "hub") {
    next.delete("surface");
  } else {
    next.set("surface", options.section);
  }

  if (options.overlay) {
    next.set("overlay", options.overlay);
  } else {
    next.delete("overlay");
  }

  const itemId = options.itemId?.trim();
  if (itemId) {
    next.set("itemId", itemId);
  } else {
    next.delete("itemId");
  }

  return next;
};
