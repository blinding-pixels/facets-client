import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type PropsWithChildren
} from "react";
import { buildCanonicalHref, canonicalPathnameForRoute } from "./redirects";
import {
  getLocationSnapshot,
  navigateToHref,
  normalizeSearch,
  replaceWindowLocation,
  subscribeToLocation
} from "./locationStore";
import { describeRoute } from "./routeAnnouncements";
import { matchAppRoute } from "./routes";
import type { AppRouterContextValue } from "./routerTypes";

const AppRouterContext = createContext<AppRouterContextValue | null>(null);

export const AppRouterProvider = ({ children }: PropsWithChildren) => {
  const location = useSyncExternalStore(subscribeToLocation, getLocationSnapshot, getLocationSnapshot);
  const route = useMemo(() => matchAppRoute(location.pathname), [location.pathname]);
  const routePathname = useMemo(() => canonicalPathnameForRoute(route), [route]);
  const canonicalHref = useMemo(
    () => buildCanonicalHref(route, location.search, location.hash),
    [location.hash, location.search, route]
  );

  useEffect(() => {
    if (canonicalHref === location.href) {
      return;
    }

    replaceWindowLocation(canonicalHref);
  }, [canonicalHref, location.href]);

  const navigate = useCallback((href: string, options?: { replace?: boolean }) => {
    navigateToHref(href, options);
  }, []);

  const replaceSearch = useCallback(
    (search: URLSearchParams | string, options?: { replace?: boolean }) => {
      const nextSearch = normalizeSearch(search);
      navigateToHref(`${routePathname}${nextSearch}${location.hash}`, { replace: options?.replace ?? true });
    },
    [location.hash, routePathname]
  );

  const value = useMemo<AppRouterContextValue>(
    () => ({
      location,
      navigate,
      replaceSearch,
      route,
      routeAnnouncement: describeRoute(route),
      routePathname
    }),
    [location, navigate, replaceSearch, route, routePathname]
  );

  return <AppRouterContext.Provider value={value}>{children}</AppRouterContext.Provider>;
};

export const useAppRouter = (): AppRouterContextValue => {
  const context = useContext(AppRouterContext);

  if (!context) {
    throw new Error("AppRouterProvider is required.");
  }

  return context;
};
