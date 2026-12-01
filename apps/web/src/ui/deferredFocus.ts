const focusStayed = (origin: Element | null): boolean => {
  const active = document.activeElement;
  return active === origin || active === null || active === document.body;
};

export const focusIfUnmoved = (
  origin: Element | null,
  target: HTMLElement | null | undefined,
  options?: FocusOptions
): void => {
  if (target && focusStayed(origin)) {
    target.focus(options);
  }
};

export const focusNextFrame = (
  target: () => HTMLElement | null | undefined,
  origin: Element | null = document.activeElement,
  options?: FocusOptions
): number => requestAnimationFrame(() => focusIfUnmoved(origin, target(), options));
