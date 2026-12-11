import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import type { MenuShortcut } from "@facets/contracts";
import { usePlatform } from "../../platform/context";
import { awaitHostQueryReread } from "../../platform/runtime/hostQueryReread";
import { filesActionFailure, spaceRefusalFailure, unreasonedFailure, type FailureMeaning } from "../../platform/failures";
import { useFailureReport } from "../../ui/error-slip";
import { documentsQueryKeys } from "../../features/documents";
import { filesQueryKeys, requestFileUpload } from "../../features/files";
import {
  DestinationPickerDialog,
  buildProjectHref,
  buildSpaceOverviewHref,
  rewriteProjectRouteSearchParams,
  rewriteSpaceOverviewRouteSearchParams,
  type SpaceDestination
} from "../../features/spaces";
import { useShellRuntime } from "../providers/ShellProvider";
import { focusCaptureInput } from "../../ui/CaptureDraft";
import { useMenuShortcut } from "./useMenuShortcut";
import { useClaimedMenuShortcuts } from "./menuShortcutClaims";
import { useSearchOverlayHotkey } from "./searchOverlayState";
import type { MatchedAppRoute } from "./routes";

interface MenuShortcutsProps {
  navigate: (href: string) => void;
  openSearch: () => void;
  route: MatchedAppRoute;
}

const openTopBarPanel = (panel: "notifications" | "quick-thoughts") => {
  const trigger = document.querySelector<HTMLElement>(`button[aria-controls='shell-${panel}-panel']`);
  if (trigger?.getAttribute("aria-expanded") !== "true") trigger?.click();
};

const filesHref = (spaceId: string, projectId: string | null, fileId: string) =>
  projectId
    ? `${buildProjectHref(spaceId, projectId)}?${rewriteProjectRouteSearchParams(new URLSearchParams(), { surface: "files", fileId })}`
    : `${buildSpaceOverviewHref(spaceId)}?${rewriteSpaceOverviewRouteSearchParams(new URLSearchParams(), { surface: "files", fileId })}`;

export const MenuShortcuts = ({ navigate, openSearch, route }: MenuShortcutsProps) => {
  const shell = useShellRuntime();
  const { documentsAdapter, filesAdapter, shellAdapter } = usePlatform();
  const queryClient = useQueryClient();
  const report = useFailureReport();
  const [picking, setPicking] = useState<"new-document" | "upload-file" | null>(null);
  const [busy, setBusy] = useState(false);
  const routeSpaceId = "spaceId" in route ? route.spaceId : null;
  const routeProjectId = route.kind === "project" ? route.projectId : null;
  const projects = shell.spacesSnapshot?.projects ?? [];
  const writableSpaces = shell.spaces.filter((space) => space.canPublish === true && space.membershipStatus !== "closed");
  const routeSpace = shell.spaces.find((space) => space.id === routeSpaceId);
  const documentSpace = routeSpace && writableSpaces.includes(routeSpace)
    && projects.some((project) => project.spaceId === routeSpace.id && project.isAccessible)
    ? routeSpace
    : null;
  const enabled = (["home", "search", "notifications", "quick-thoughts", "settings", "sidebar"] as MenuShortcut[]).concat(
    routeSpace?.membershipStatus === "closed" ? [] : ["capture"],
    documentSpace ? ["new-document"] : [],
    writableSpaces.length > 0 ? ["upload-file"] : [],
    useClaimedMenuShortcuts()
  );
  const enabledKey = enabled.join(" ");

  useEffect(() => {
    void shellAdapter.setMenuShortcuts?.(enabledKey.split(" ") as MenuShortcut[]).catch(() => undefined);
  }, [enabledKey, shellAdapter]);
  useEffect(() => () => void shellAdapter.setMenuShortcuts?.([]).catch(() => undefined), [shellAdapter]);

  useSearchOverlayHotkey(openSearch);
  useEffect(() => {
    let disposed = false;
    let unsubscribe = () => {};
    void shellAdapter
      .subscribeNotificationRoute?.(navigate)
      .then((cleanup) => {
        if (disposed) cleanup();
        else unsubscribe = cleanup;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [navigate, shellAdapter]);
  useMenuShortcut("home", () => navigate("/home"));
  useMenuShortcut("capture", focusCaptureInput);
  useMenuShortcut("notifications", () => openTopBarPanel("notifications"));
  useMenuShortcut("quick-thoughts", () => openTopBarPanel("quick-thoughts"));
  useMenuShortcut("new-document", () => setPicking("new-document"));
  useMenuShortcut("upload-file", () => setPicking("upload-file"));

  const run = async (
    destination: SpaceDestination,
    failureWords: string,
    act: (projectId: string | null) => Promise<FailureMeaning | null>
  ) => {
    if (busy) return;
    setBusy(true);
    const projectId = destination.kind === "project" ? destination.projectId : null;
    const failure = await act(projectId).catch(() => unreasonedFailure(failureWords));
    setBusy(false);
    if (failure) report(failure, { retry: { label: "Try again", run: () => void run(destination, failureWords, act) } });
  };

  const createDocument = (destination: SpaceDestination) =>
    run(destination, "Facets could not create a new document.", async (projectId) => {
      if (!projectId) return null;
      const created = await documentsAdapter.createProjectDocument({ spaceId: destination.spaceId, sourceProjectId: projectId });
      if (!created.document) {
        return created.unavailableReason
          ? spaceRefusalFailure(created.unavailableReason)
          : unreasonedFailure("Facets could not create a new document.");
      }
      await awaitHostQueryReread(queryClient, { exact: true, queryKey: documentsQueryKeys.list(destination.spaceId, projectId) });
      setPicking(null);
      navigate(
        `${buildProjectHref(destination.spaceId, projectId)}?${rewriteProjectRouteSearchParams(new URLSearchParams(), {
          surface: "documents",
          documentId: created.document.documentId
        })}`
      );
      return null;
    });

  const uploadFile = (destination: SpaceDestination) =>
    run(destination, "Facets could not add the selected file.", async (projectId) => {
      const response = await requestFileUpload(filesAdapter, destination.spaceId, projectId);
      if (response.unavailableReason === "picker-dismissed") {
        setPicking(null);
        return null;
      }
      if (!response.file) {
        return response.status === "applied"
          ? unreasonedFailure("Facets could not confirm the added file.")
          : filesActionFailure(response.status, response.unavailableReason);
      }
      await awaitHostQueryReread(queryClient, {
        exact: true,
        queryKey: filesQueryKeys.list(projectId ? "project" : "space", destination.spaceId, projectId)
      });
      setPicking(null);
      navigate(filesHref(destination.spaceId, projectId, response.file.fileId));
      return null;
    });

  if (picking === "new-document" && documentSpace) {
    return (
      <DestinationPickerDialog
        title="New document"
        confirmLabel="Create document"
        spaces={[documentSpace]}
        projects={projects}
        allowSpace={false}
        initial={{ spaceId: documentSpace.id, projectId: routeProjectId }}
        busy={busy}
        onConfirm={(destination) => void createDocument(destination)}
        onDismiss={() => setPicking(null)}
      />
    );
  }
  if (picking === "upload-file" && writableSpaces.length > 0) {
    const initialSpace = writableSpaces.find((space) => space.id === routeSpaceId) ?? writableSpaces[0];
    return (
      <DestinationPickerDialog
        title="Upload a file"
        confirmLabel="Choose file…"
        spaces={writableSpaces}
        projects={projects}
        allowSpace
        initial={{ spaceId: initialSpace.id, projectId: initialSpace.id === routeSpaceId ? routeProjectId : null }}
        busy={busy}
        onConfirm={(destination) => void uploadFile(destination)}
        onDismiss={() => setPicking(null)}
      />
    );
  }
  return null;
};
