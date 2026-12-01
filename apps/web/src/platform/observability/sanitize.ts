export const createCorrelationId = (): string => {
  const random = Math.random().toString(36).slice(2, 10);
  return `web-${Date.now().toString(36)}-${random}`;
};

export const sanitizeRoutePattern = (pathname = window.location.pathname): string => {
  const normalizedPathname = pathname.replace(/\/+$/, "") || "/";

  if (normalizedPathname === "/" || normalizedPathname === "/home" || normalizedPathname === "/spaces") {
    return normalizedPathname;
  }

  if (/^\/spaces\/[^/]+\/overview$/.test(normalizedPathname)) {
    return "/spaces/:spaceId/overview";
  }

  if (/^\/spaces\/[^/]+\/projects$/.test(normalizedPathname)) {
    return "/spaces/:spaceId/projects";
  }

  if (/^\/spaces\/[^/]+\/projects\/[^/]+$/.test(normalizedPathname)) {
    return "/spaces/:spaceId/projects/:projectId";
  }

  if (/^\/spaces\/[^/]+$/.test(normalizedPathname)) {
    return "/spaces/:spaceId";
  }

  return "unknown";
};
