import { useEffect, useRef, type ReactNode } from "react";
import { useAppRouter } from "../router/AppRouterContext";
import { useLiveAnnouncer } from "../../ui/LiveAnnouncer";
import { focusRouteTarget, isHeading, routeFocusTarget } from "../router/routeReadyFocus";

export const RouteFocusProvider = ({ children }: { children: ReactNode }) => {
  const { routeAnnouncement, routePathname } = useAppRouter();
  const { announcePolite } = useLiveAnnouncer();
  const pendingFocusPathnameRef = useRef<string | null>(null);
  const lastFocusedRoutePathnameRef = useRef<string | null>(null);

  useEffect(() => {
    if (
      pendingFocusPathnameRef.current === routePathname ||
      lastFocusedRoutePathnameRef.current === routePathname
    ) {
      return;
    }

    pendingFocusPathnameRef.current = routePathname;
    lastFocusedRoutePathnameRef.current = routePathname;

    const origin = document.activeElement;
    const timeoutId = window.setTimeout(() => {
      pendingFocusPathnameRef.current = null;
      const focusTarget = routeFocusTarget();
      if (!isHeading(focusTarget)) {
        announcePolite(routeAnnouncement);
      }
      focusRouteTarget(origin, focusTarget);
    }, 0);

    return () => {
      window.clearTimeout(timeoutId);
      if (pendingFocusPathnameRef.current === routePathname) {
        pendingFocusPathnameRef.current = null;
      }
    };
  }, [announcePolite, routeAnnouncement, routePathname]);

  return <>{children}</>;
};
