import { useContext } from "react";
import { useQuery } from "@tanstack/react-query";
import { PlatformContext } from "../../../platform/context";
import { filesQueryKeys } from "./queryKeys";
import type { ProjectFilesSurfaceTarget } from "../types";

export const useGetMoreStorage = (
  target: ProjectFilesSurfaceTarget | null,
  storageShort: boolean,
): (() => void) | null => {
  const platform = useContext(PlatformContext);
  const accountAdapter = platform?.accountAdapter;
  const spacesAdapter = platform?.spacesAdapter;
  const spaceId = target?.spaceId ?? "";
  const asked = Boolean(target?.ownsSpace && storageShort && accountAdapter && spacesAdapter);
  const storage = useQuery({
    enabled: asked,
    queryKey: filesQueryKeys.spaceStorage(spaceId),
    queryFn: () => spacesAdapter!.queryStorage({ spaceId }),
  });
  if (!asked || !accountAdapter || storage.data?.summary?.pool !== "account") {
    return null;
  }
  return () => void accountAdapter.openBilling({ page: "personal-storage" });
};
