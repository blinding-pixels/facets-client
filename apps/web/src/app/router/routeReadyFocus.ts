import { useEffect, useLayoutEffect, useRef } from "react";
import { focusIfUnmoved } from "../../ui/deferredFocus";

export const routeFocusTarget = (root: ParentNode = document): HTMLElement | null =>
  root.querySelector<HTMLElement>("[data-route-focus-target='true']") ??
  root.querySelector<HTMLElement>("main h1, main h2") ??
  root.querySelector<HTMLElement>("#main-content");

export const isHeading = (element: Element | null): boolean => /^H[1-6]$/.test(element?.tagName ?? "");

export const focusRouteTarget = (
  origin: Element | null,
  target: HTMLElement | null,
  options?: FocusOptions
): void => {
  if (!target) {
    return;
  }
  if (target.tabIndex < 0) {
    target.tabIndex = -1;
  }
  focusIfUnmoved(isHeading(document.activeElement) ? document.activeElement : origin, target, options);
};

export const useRouteReadyFocus = (ready: boolean, focusKey: string) => {
  const originRef = useRef<Element | null>(null);
  const focusedKeyRef = useRef<string | null>(null);

  useLayoutEffect(() => {
    originRef.current = document.activeElement;
  }, [focusKey]);

  useEffect(() => {
    if (!ready || focusedKeyRef.current === focusKey) {
      return;
    }

    const timeoutId = window.setTimeout(() => {
      const focusTarget = routeFocusTarget();
      if (!focusTarget) {
        return;
      }
      focusRouteTarget(originRef.current, focusTarget);
      focusedKeyRef.current = focusKey;
    }, 0);

    return () => window.clearTimeout(timeoutId);
  }, [focusKey, ready]);
};
