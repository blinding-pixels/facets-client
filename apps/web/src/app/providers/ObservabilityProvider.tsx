import { useEffect, useRef, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { installObservability, type ObservabilityInstallResult } from "../../platform/observability";
import { usePlatform } from "../../platform/context";
import { runtimeQueryKeys } from "../../platform/runtime";

export const ObservabilityProvider = ({ children }: { children: ReactNode }) => {
  const { runtimeAdapter } = usePlatform();
  const diagnosticsQuery = useQuery({
    queryKey: runtimeQueryKeys.diagnostics,
    queryFn: runtimeAdapter.getDiagnosticsStatus,
    staleTime: Infinity,
    retry: false,
  });
  const diagnosticsStatus = diagnosticsQuery.data ?? null;
  const activeInstallIdRef = useRef<number | null>(null);
  const nextInstallIdRef = useRef(0);

  useEffect(() => {
    if (!diagnosticsStatus) {
      return;
    }
    const installId = nextInstallIdRef.current + 1;
    nextInstallIdRef.current = installId;
    activeInstallIdRef.current = installId;
    let disposed = false;
    let installation: ObservabilityInstallResult | null = null;

    void installObservability({ status: diagnosticsStatus })
      .then((result) => {
        if (disposed) {
          result.dispose();
          return;
        }

        installation = result;
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      if (activeInstallIdRef.current === installId) {
        activeInstallIdRef.current = null;
        installation?.dispose();
      }
    };
  }, [diagnosticsStatus]);

  return children;
};
