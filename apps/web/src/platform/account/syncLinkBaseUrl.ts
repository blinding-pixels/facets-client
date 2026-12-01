const syncLinkBaseUrlEnv = "VITE_FACETS_SYNC_LINK_BASE_URL";

export function syncLinkWebsiteBaseUrl(): string | null {
  const value = import.meta.env[syncLinkBaseUrlEnv];
  if (typeof value !== "string") {
    return null;
  }

  const trimmed = value.trim();
  return trimmed ? trimmed : null;
}
