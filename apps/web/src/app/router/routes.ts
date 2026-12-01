import type { ShellContextKind } from "@facets/contracts";

export type MatchedAppRoute =
  | {
      activeContext: "home";
      kind: "root-redirect";
      pathname: string;
    }
  | {
      activeContext: "home";
      kind: "home";
      pathname: string;
    }
  | {
      activeContext: "space";
      kind: "spaces";
      pathname: string;
    }
  | {
      activeContext: "space";
      kind: "space-redirect";
      pathname: string;
      spaceId: string;
    }
  | {
      activeContext: "space";
      kind: "space-overview";
      pathname: string;
      spaceId: string;
    }
  | {
      activeContext: "space";
      kind: "space-projects";
      pathname: string;
      spaceId: string;
    }
  | {
      activeContext: "project";
      kind: "project";
      pathname: string;
      spaceId: string;
      projectId: string;
    }
  | {
      activeContext: ShellContextKind;
      kind: "not-found";
      pathname: string;
    };

export const matchAppRoute = (pathname: string): MatchedAppRoute => {
  const normalizedPathname = normalizePathname(pathname);

  if (normalizedPathname === "/") {
    return {
      activeContext: "home",
      kind: "root-redirect",
      pathname: normalizedPathname
    };
  }

  if (normalizedPathname === "/home") {
    return {
      activeContext: "home",
      kind: "home",
      pathname: normalizedPathname
    };
  }

  if (normalizedPathname === "/spaces") {
    return {
      activeContext: "space",
      kind: "spaces",
      pathname: normalizedPathname
    };
  }

  const projectMatch = normalizedPathname.match(/^\/spaces\/([^/]+)\/projects\/([^/]+)$/);

  if (projectMatch) {
    return {
      activeContext: "project",
      kind: "project",
      pathname: normalizedPathname,
      spaceId: decodePathSegment(projectMatch[1]),
      projectId: decodePathSegment(projectMatch[2])
    };
  }

  const projectsMatch = normalizedPathname.match(/^\/spaces\/([^/]+)\/projects$/);

  if (projectsMatch) {
    return {
      activeContext: "space",
      kind: "space-projects",
      pathname: normalizedPathname,
      spaceId: decodePathSegment(projectsMatch[1])
    };
  }

  const overviewMatch = normalizedPathname.match(/^\/spaces\/([^/]+)\/overview$/);

  if (overviewMatch) {
    return {
      activeContext: "space",
      kind: "space-overview",
      pathname: normalizedPathname,
      spaceId: decodePathSegment(overviewMatch[1])
    };
  }

  const spaceRedirectMatch = normalizedPathname.match(/^\/spaces\/([^/]+)$/);

  if (spaceRedirectMatch) {
    return {
      activeContext: "space",
      kind: "space-redirect",
      pathname: normalizedPathname,
      spaceId: decodePathSegment(spaceRedirectMatch[1])
    };
  }

  return {
    activeContext: "home",
    kind: "not-found",
    pathname: normalizedPathname
  };
};

export const encodePathSegment = (value: string): string => encodeURIComponent(value);

const decodePathSegment = (value: string): string => {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
};

const normalizePathname = (pathname: string): string => {
  if (!pathname) {
    return "/";
  }

  const normalized = pathname.replace(/\/+$/, "");
  return normalized.length === 0 ? "/" : normalized;
};
