import { useCallback, useState } from "react";
import { useAccountStatus } from "../providers/AccountStatusProvider";
import { useRuntimeStatus } from "../providers/RuntimeStatusProvider";
import { useShellRuntime } from "../providers/ShellProvider";
import { useDeleteSpaceDialog } from "../../features/spaces";
import { AppRouteView } from "./AppRouteView";
import { useAppRouter } from "./AppRouterContext";
import { useSearchOverlayHotkey } from "./searchOverlayState";
import { useRouterShellProps } from "./useRouterShellProps";

export { AppRouterProvider } from "./AppRouterContext";

export const AppRouter = () => {
  const { accountStatus } = useAccountStatus();
  const { backgroundStatus, runtimeStatus } = useRuntimeStatus();
  const { route, navigate } = useAppRouter();
  const shell = useShellRuntime();
  const [searchOpen, setSearchOpen] = useState(false);
  const openSearch = useCallback(() => {
    setSearchOpen(true);
  }, []);

  useSearchOverlayHotkey(openSearch);

  const deleteSpaceDialog = useDeleteSpaceDialog({
    spaces: shell.spaces,
    navigate,
    reportStatus: shell.reportStatus
  });
  const shellProps = useRouterShellProps({
    accountStatus,
    navigate,
    notificationsBlocked: backgroundStatus?.notificationsBlocked ?? false,
    onRequestDeleteSpace: deleteSpaceDialog.requestDeleteSpace,
    openSearch,
    route,
    runtimeStatus,
    searchOpen,
    setSearchOpen
  });

  return (
    <>
      <AppRouteView
        navigate={navigate}
        onRequestDeleteSpace={deleteSpaceDialog.requestDeleteSpace}
        route={route}
        setSearchOpen={setSearchOpen}
        shellProps={shellProps}
      />
      {deleteSpaceDialog.dialog}
    </>
  );
};
