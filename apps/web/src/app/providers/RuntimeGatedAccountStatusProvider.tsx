import { useRef, type ReactNode } from "react";
import { AccountStatusProvider } from "./AccountStatusProvider";
import { useRuntimeStatus } from "./RuntimeStatusProvider";

export const RuntimeGatedAccountStatusProvider = ({
  children,
}: {
  children: ReactNode;
}) => {
  const { runtimeStatus } = useRuntimeStatus();
  const statusQueryEnabled = runtimeStatus?.locked === false;
  const authorityGeneration = runtimeStatus?.authorityGeneration;
  const firstUnlockedAuthorityGenerationRef = useRef<number | undefined>(undefined);
  if (statusQueryEnabled) {
    firstUnlockedAuthorityGenerationRef.current ??= authorityGeneration;
  }

  return (
    <AccountStatusProvider
      key={
        firstUnlockedAuthorityGenerationRef.current === undefined ||
        authorityGeneration === firstUnlockedAuthorityGenerationRef.current
          ? "first-unlocked-authority"
          : authorityGeneration
      }
      statusQueryEnabled={statusQueryEnabled}
    >
      {children}
    </AccountStatusProvider>
  );
};
