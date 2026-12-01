export const accountQueryKeys = {
  all: ["account"] as const,
  status: ["account", "status"] as const,
  devices: ["account", "devices"] as const,
  backup: ["account", "backup"] as const,
} as const;
