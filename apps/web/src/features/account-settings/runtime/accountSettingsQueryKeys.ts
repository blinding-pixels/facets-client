export const accountSettingsQueryKeys = {
  all: ["account-settings"] as const,
  snapshot: (deviceTimeZone: string) => ["account-settings", deviceTimeZone] as const,
} as const;
