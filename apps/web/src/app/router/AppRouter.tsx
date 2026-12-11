import { useCallback, useState } from "react";
import { useAccountStatus } from "../providers/AccountStatusProvider";
import { useAppRuntime } from "../providers/AppRuntimeProvider";
import { useBlossomReady } from "../shell/blossom/BlossomCover";
import { useRuntimeStatus } from "../providers/RuntimeStatusProvider";
import { useShellRuntime } from "../providers/ShellProvider";
import { useDeleteSpaceDialog } from "../../features/spaces";
import { AppRouteView } from "./AppRouteView";
import { useAppRouter } from "./AppRouterContext";
import { MenuShortcuts } from "./MenuShortcuts";
import { MenuShortcutClaimsProvider } from "./menuShortcutClaims";
import { useRouterShellProps } from "./useRouterShellProps";

export { AppRouterProvider } from "./AppRouterContext";

export const AppRouter = () => {
  const { accountStatus } = useAccountStatus();
  const { backgroundStatus, requestStartOver, runtimeStatus } = useRuntimeStatus();
  const { route, navigate } = useAppRouter();
  const shell = useShellRuntime();
  useBlossomReady(!useAppRuntime().isLoading);
  const [searchOpen, setSearchOpen] = useState(false);
  const [likelySpaceId, setLikelySpaceId] = useState<string | null>(null);
  const openSearch = useCallback(() => {
    setSearchOpen(true);
  }, []);

  const deleteSpaceDialog = useDeleteSpaceDialog({
    spaces: shell.spaces,
    navigate,
    reportStatus: shell.reportStatus
  });
  const shellProps = useRouterShellProps({
    accountStatus,
    likelySpaceId,
    navigate,
    notificationsBlocked: backgroundStatus?.notificationsBlocked ?? false,
    onRequestDeleteSpace: deleteSpaceDialog.requestDeleteSpace,
    onStartOver: requestStartOver,
    openSearch,
    route,
    runtimeStatus,
    searchOpen,
    setSearchOpen
  });

  return (
    <MenuShortcutClaimsProvider>
      <AppRouteView
        navigate={navigate}
        onLikelySpaceChange={setLikelySpaceId}
        onRequestDeleteSpace={deleteSpaceDialog.requestDeleteSpace}
        route={route}
        setSearchOpen={setSearchOpen}
        shellProps={shellProps}
      />
      {deleteSpaceDialog.dialog}
      <MenuShortcuts navigate={navigate} openSearch={openSearch} route={route} />
    </MenuShortcutClaimsProvider>
  );
};
