export const runtimeQueryKeys = {
  all: ["runtime"] as const,
  backend: ["runtime", "backend"] as const,
  background: ["runtime", "background"] as const,
  relay: ["runtime", "relay"] as const,
  diagnostics: ["runtime", "diagnostics"] as const,
} as const;

export const syncActivityQueryKey = ["sync-activity"] as const;

export const isRuntimeQueryKey = (queryKey: readonly unknown[]): boolean =>
  queryKey[0] === runtimeQueryKeys.all[0];
