import type { RouterLocation } from "./routerTypes";

const routerChangeEventName = "facets-router-change";

let cachedLocationSnapshot: RouterLocation | null = null;

const dispatchRouterChange = () => {
  window.dispatchEvent(new Event(routerChangeEventName));
};

export const getLocationSnapshot = (): RouterLocation => {
  const nextSnapshot: RouterLocation = {
    hash: window.location.hash,
    href: `${window.location.pathname}${window.location.search}${window.location.hash}`,
    pathname: window.location.pathname,
    search: window.location.search
  };

  if (cachedLocationSnapshot?.href === nextSnapshot.href) {
    return cachedLocationSnapshot;
  }

  cachedLocationSnapshot = nextSnapshot;
  return nextSnapshot;
};

export const subscribeToLocation = (callback: () => void): (() => void) => {
  window.addEventListener("popstate", callback);
  window.addEventListener(routerChangeEventName, callback);

  return () => {
    window.removeEventListener("popstate", callback);
    window.removeEventListener(routerChangeEventName, callback);
  };
};

export const navigateToHref = (href: string, options?: { replace?: boolean }) => {
  if (options?.replace) {
    window.history.replaceState({}, "", href);
  } else {
    window.history.pushState({}, "", href);
  }

  dispatchRouterChange();
};

export const replaceWindowLocation = (href: string) => {
  window.history.replaceState({}, "", href);
  dispatchRouterChange();
};

export const normalizeSearch = (search: URLSearchParams | string): string => {
  if (search instanceof URLSearchParams) {
    const value = search.toString();
    return value.length > 0 ? `?${value}` : "";
  }

  if (!search) {
    return "";
  }

  return search.startsWith("?") ? search : `?${search}`;
};
