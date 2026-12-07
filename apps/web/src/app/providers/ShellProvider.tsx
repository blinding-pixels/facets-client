import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useMutation } from "@tanstack/react-query";
import type {
  CaptureApplyRequestEventDto,
  CaptureEditableDraftDto,
  CapturePreviewRequestDto,
  CapturePreviewResultDto,
  CaptureSubmitRequestDto,
  CaptureSubmitResponseDto,
  SpaceRefusalReasonDto,
  CaptureSurfaceScopeDto,
  QuerySpacesReadModelResponseDto,
  QuerySearchContextDto,
  ShellProfile,
  ShellSpaceItem,
} from "@facets/contracts";
import { AccountDateTimeDisplaySync, SoundsSettingSync } from "../../features/account-settings";
import { facetsSounds } from "../../ui/sounds/facetsSounds";
import { usePlatform } from "../../platform/context";
import type { ShellNotification } from "../shell/notifications";
import type { QuickThought } from "../shell/quick-thoughts";
import {
  projectSearchResult,
  type RoutedSearchResult
} from "../router/searchResultProjection";
import {
  mapShellNotifications,
  mapShellQuickThoughts,
  mapShellSpaces,
} from "./shellRuntimeState";
import { useAppRuntime } from "./AppRuntimeProvider";
import {
  captureDefaultSpaceFailure,
  captureSubmitFailure,
  unconfirmedCaptureShellFailure,
  isSpaceRefusalReason,
  spaceRefusalFailure,
} from "../../platform/failures";
import { useFailureReport } from "../../ui/error-slip";
import { createClientMutationId } from "../../platform/runtime/clientMutationIds";
import { useWallClock } from "../../platform/runtime";

interface CaptureRequestTemporalContext {
  locale: string;
  nowIso: string;
  timezone: string;
}

interface CaptureApplyCompletionState {
  readonly response: Promise<CaptureSubmitResponseDto>;
  completionInFlight: boolean;
}

interface CaptureApplyMutationState {
  readonly requestFingerprint: string;
  readonly response: Promise<CaptureSubmitResponseDto>;
}

type ShellSearchResult = RoutedSearchResult;

interface ShellRuntimeContextValue {
  captureResultLabel: string | null;
  dismissQuickThought: (itemId: string) => Promise<void>;
  markNotificationRead: (notificationId: string) => Promise<void>;
  retryMembershipAction: (actionId: string, spaceId: string) => Promise<void>;
  profile: ShellProfile;
  profileMenuLabel: string;
  quickThoughts: QuickThought[];
  refresh: () => Promise<void>;
  reportStatus: (message: string) => void;
  runSearch: (
    query: string,
    context?: QuerySearchContextDto | null,
  ) => Promise<ShellSearchResult[]>;
  spaces: ShellSpaceItem[];
  spacesSnapshot: QuerySpacesReadModelResponseDto | null;
  previewCapture: (
    text: string,
    scope: CaptureSurfaceScopeDto,
  ) => Promise<CapturePreviewResultDto>;
  submitCapture: (
    sourceText: string,
    draft: CaptureEditableDraftDto,
    scope: CaptureSurfaceScopeDto,
    assigneeMemberIds?: string[],
  ) => Promise<CaptureSubmitResponseDto>;
  warmCaptureParser: () => void;
  notifications: ShellNotification[];
}

const ShellRuntimeContext = createContext<ShellRuntimeContextValue | null>(
  null,
);

export const ShellProvider = ({ children }: { children: ReactNode }) => {
  const { searchAdapter, shellAdapter, spacesAdapter } = usePlatform();
  const report = useFailureReport();
  const appRuntime = useAppRuntime();
  const [captureResultLabel, setCaptureResultLabel] = useState<string | null>(
    null,
  );
  const lastAppliedShellGenerationRef = useRef(0);
  const captureApplyCompletionsRef = useRef<Map<string, CaptureApplyCompletionState>>(new Map());
  const captureApplyMutationsRef = useRef<Map<string, CaptureApplyMutationState>>(new Map());
  const lastCapturePreviewRef = useRef<{
    sourceText: string;
    context: CaptureRequestTemporalContext;
  } | null>(null);

  const homeSnapshot = appRuntime.homeSnapshot;
  const spacesSnapshot = appRuntime.spacesSnapshot;
  const profileResponse = appRuntime.profileSnapshot;
  const profile = profileResponse?.profile ?? DEFAULT_PROFILE;
  const profileMenuLabel = profileResponse?.menuLabel ?? "Menu";
  const refresh = appRuntime.refresh;

  const applyAuthoritativeShellState = useCallback(
    (
      shellState: CaptureSubmitResponseDto["shellState"] | undefined,
    ): boolean => {
      if (
        !shellState ||
        shellState.shellStateGeneration <= lastAppliedShellGenerationRef.current
      ) {
        return false;
      }

      lastAppliedShellGenerationRef.current = shellState.shellStateGeneration;
      appRuntime.applyHomeSnapshot(shellState.homeReadModel);
      return true;
    },
    [appRuntime],
  );

  const today = useWallClock();
  const notifications = useMemo(
    () => mapShellNotifications(homeSnapshot, today),
    [homeSnapshot, today],
  );
  const quickThoughts = useMemo(
    () => mapShellQuickThoughts(homeSnapshot, today),
    [homeSnapshot, today],
  );
  const spaces = useMemo(
    () => mapShellSpaces(spacesSnapshot),
    [spacesSnapshot],
  );

  const { mutateAsync: markNotificationReadAsync } = useMutation({
    mutationFn: (request: { notificationId: string }) =>
      shellAdapter.markNotificationRead(request),
  });
  const { mutateAsync: retryMembershipActionAsync } = useMutation({
    mutationFn: (request: { actionId: string; spaceId: string }) =>
      spacesAdapter.retryMembershipAction(request),
  });
  const { mutateAsync: dismissQuickThoughtAsync } = useMutation({
    mutationFn: (request: {
      clientMutationId: string;
      itemId: string;
    }) => shellAdapter.dismissQuickThought(request),
  });
  const { mutateAsync: submitCaptureAsync } = useMutation({
    mutationFn: (request: CaptureSubmitRequestDto) =>
      shellAdapter.submitCapture(request),
  });

  const markNotificationRead = useCallback(
    async (notificationId: string) => {
      try {
        const response = await markNotificationReadAsync({ notificationId });
        if (response.status !== "applied") {
          setCaptureResultLabel(report(response.unavailableReason
            ? spaceRefusalFailure(response.unavailableReason)
            : unconfirmedCaptureShellFailure("notification")));
          return;
        }
        setCaptureResultLabel("Notification marked read.");
        if (!applyAuthoritativeShellState(response.shellState)) {
          const [refreshResult] = await Promise.allSettled([refresh()]);
          if (refreshResult.status === "rejected") {
            setCaptureResultLabel("Notification marked read. It may take a moment to show up.");
          }
        }
      } catch {
        setCaptureResultLabel(report(unconfirmedCaptureShellFailure("notification")));
      }
    },
    [applyAuthoritativeShellState, markNotificationReadAsync, refresh, report],
  );

  const retryMembershipAction = useCallback(
    async (actionId: string, spaceId: string) => {
      try {
        const response = await retryMembershipActionAsync({ actionId, spaceId });
        if (response.status === "pending" || response.status === "applied" || response.status === "replayed") {
          setCaptureResultLabel("Membership change submitted.");
          return;
        }
        const reason = response.unavailableReason ?? response.denialReason ?? null;
        setCaptureResultLabel(
          report(isSpaceRefusalReason(reason) ? spaceRefusalFailure(reason) : unconfirmedCaptureShellFailure("membership")),
        );
      } catch {
        setCaptureResultLabel(report(unconfirmedCaptureShellFailure("membership")));
      }
    },
    [retryMembershipActionAsync, report],
  );

  const dismissQuickThought = useCallback(
    async (itemId: string) => {
      try {
        const response = await dismissQuickThoughtAsync({
          itemId,
          clientMutationId: createClientMutationId("quick-thought-dismiss"),
        });
        if (response.status !== "applied") {
          setCaptureResultLabel(report(response.unavailableReason
            ? spaceRefusalFailure(response.unavailableReason)
            : unconfirmedCaptureShellFailure("thought")));
          return;
        }
        setCaptureResultLabel("Quick thought dismissed.");
        if (!applyAuthoritativeShellState(response.shellState)) {
          const [refreshResult] = await Promise.allSettled([refresh()]);
          if (refreshResult.status === "rejected") {
            setCaptureResultLabel("Quick thought dismissed. It may take a moment to show up.");
          }
        }
      } catch {
        setCaptureResultLabel(report(unconfirmedCaptureShellFailure("thought")));
      }
    },
    [applyAuthoritativeShellState, dismissQuickThoughtAsync, refresh, report],
  );

  const captureRequestContext = useCallback(
    (
      text: string,
      scope: CaptureSurfaceScopeDto,
    ): CapturePreviewRequestDto => ({
      text,
      nowIso: new Date().toISOString(),
      timezone:
        typeof Intl !== "undefined"
          ? Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"
          : "UTC",
      locale:
        typeof navigator !== "undefined" && navigator.language
          ? navigator.language
          : "en-US",
      scope,
    }),
    [],
  );

  const previewCapture = useCallback(
    async (text: string, scope: CaptureSurfaceScopeDto) => {
      const context = captureRequestContext(text, scope);
      lastCapturePreviewRef.current = {
        sourceText: text,
        context: {
          locale: context.locale ?? "en-US",
          nowIso: context.nowIso ?? new Date().toISOString(),
          timezone: context.timezone,
        },
      };
      return shellAdapter.previewCapture(context);
    },
    [captureRequestContext, shellAdapter],
  );

  const warmCaptureParser = useCallback(() => {
    void shellAdapter.warmCaptureParser?.().catch(() => undefined);
  }, [shellAdapter]);

  const forgetCapturePreview = useCallback((sourceText: string) => {
    if (lastCapturePreviewRef.current?.sourceText === sourceText) {
      lastCapturePreviewRef.current = null;
    }
  }, []);

  const submitCaptureRequest = useCallback(
    async (
      request: CaptureSubmitRequestDto,
      captureApplyCapability?: string,
    ): Promise<CaptureSubmitResponseDto> => {
      const { sourceText, draft, scope, clientMutationId, assigneeMemberIds } = request;
      const context: CaptureRequestTemporalContext = {
        locale: request.locale ?? "en-US",
        nowIso: request.nowIso ?? new Date().toISOString(),
        timezone: request.timezone,
      };

      let response: CaptureSubmitResponseDto;
      try {
        response = await submitCaptureAsync({
          clientMutationId,
          sourceText,
          draft,
          nowIso: context.nowIso,
          timezone: context.timezone,
          locale: context.locale,
          scope,
          captureApplyCapability,
          assigneeMemberIds,
        });
      } catch {
        response = captureUnavailable();
      }
      setCaptureResultLabel(response.status !== "applied"
        ? report(captureSubmitFailure(response.unavailableReason))
        : [response.message, response.unavailableReason && report(captureDefaultSpaceFailure(response.unavailableReason))]
          .filter(Boolean).join(" "));
      if (response.status !== "applied") {
        return response;
      }

      facetsSounds.play("done");
      forgetCapturePreview(sourceText);

      const shellStateApplied = applyAuthoritativeShellState(response.shellState);
      if (!shellStateApplied) {
        await Promise.allSettled([refresh()]);
      }
      return response;
    },
    [
      applyAuthoritativeShellState,
      forgetCapturePreview,
      refresh,
      submitCaptureAsync,
      report,
    ],
  );

  const submitCapture = useCallback(
    async (
      sourceText: string,
      draft: CaptureEditableDraftDto,
      scope: CaptureSurfaceScopeDto,
      assigneeMemberIds?: string[],
    ) => {
      const lastPreview = lastCapturePreviewRef.current;
      const context =
        lastPreview?.sourceText === sourceText
          ? lastPreview.context
          : captureRequestContext(sourceText, scope);

      return submitCaptureRequest({
        clientMutationId: createClientMutationId("capture"),
        sourceText,
        draft,
        nowIso: context.nowIso,
        timezone: context.timezone,
        locale: context.locale,
        scope,
        assigneeMemberIds,
      });
    },
    [captureRequestContext, submitCaptureRequest, report],
  );

  const submitCaptureRequestRef = useRef(submitCaptureRequest);
  submitCaptureRequestRef.current = submitCaptureRequest;

  useEffect(() => {
    let disposed = false;
    let unsubscribe: () => void = () => undefined;

    void shellAdapter
      .subscribeCaptureApplyRequest((event: CaptureApplyRequestEventDto) => {
        if (disposed) {
          return;
        }
        let completion = captureApplyCompletionsRef.current.get(event.requestId);
        if (!completion) {
          const requestFingerprint = JSON.stringify(event.request);
          const existingMutation = captureApplyMutationsRef.current.get(
            event.request.clientMutationId,
          );
          const response = existingMutation
            ? existingMutation.requestFingerprint === requestFingerprint
              ? existingMutation.response
              : Promise.resolve(captureUnavailable())
            : submitCaptureRequestRef.current(
                event.request,
                event.captureApplyCapability,
              )
                .catch(() => captureUnavailable());
          if (!existingMutation) {
            captureApplyMutationsRef.current.set(event.request.clientMutationId, {
              requestFingerprint,
              response,
            });
            void response.then((outcome) => {
              if (
                outcome.status !== "applied" &&
                captureApplyMutationsRef.current.get(event.request.clientMutationId)?.response ===
                  response
              ) {
                captureApplyMutationsRef.current.delete(event.request.clientMutationId);
              }
            });
          }
          completion = { response, completionInFlight: false };
          captureApplyCompletionsRef.current.set(event.requestId, completion);
        }
        if (completion.completionInFlight) {
          return;
        }
        completion.completionInFlight = true;
        const pendingCompletion = completion;
        void pendingCompletion.response
          .then((response) =>
            shellAdapter.completeCaptureApply({ requestId: event.requestId, response }),
          )
          .then(() => {
            if (captureApplyCompletionsRef.current.get(event.requestId) === pendingCompletion) {
              captureApplyCompletionsRef.current.delete(event.requestId);
            }
          })
          .catch(() => undefined)
          .finally(() => {
            pendingCompletion.completionInFlight = false;
          });
      })
      .then((nextUnsubscribe) => {
        if (disposed) {
          nextUnsubscribe();
          return;
        }
        unsubscribe = nextUnsubscribe;
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unsubscribe();
    };
  }, [shellAdapter]);

  const runSearch = useCallback(
    async (
      query: string,
      context?: QuerySearchContextDto | null,
    ): Promise<ShellSearchResult[]> => {
      const response = await searchAdapter.query({
        query,
        limit: 25,
        context: context ?? null,
      });

      return response.results.flatMap((result) => {
        const projected = projectSearchResult(result);
        return projected ? [projected] : [];
      });
    },
    [searchAdapter],
  );

  const reportStatus = useCallback((message: string) => {
    setCaptureResultLabel(message);
  }, []);

  const value = useMemo<ShellRuntimeContextValue>(
    () => ({
      captureResultLabel,
      dismissQuickThought,
      markNotificationRead,
      retryMembershipAction,
      profile,
      profileMenuLabel,
      previewCapture,
      quickThoughts,
      refresh,
      reportStatus,
      runSearch,
      spaces,
      spacesSnapshot,
      submitCapture,
      warmCaptureParser,
      notifications,
    }),
    [
      captureResultLabel,
      dismissQuickThought,
      markNotificationRead,
      retryMembershipAction,
      profile,
      profileMenuLabel,
      previewCapture,
      quickThoughts,
      refresh,
      reportStatus,
      runSearch,
      spaces,
      spacesSnapshot,
      submitCapture,
      warmCaptureParser,
      notifications,
    ],
  );

  return (
    <ShellRuntimeContext.Provider value={value}>
      <AccountDateTimeDisplaySync />
      <SoundsSettingSync />
      {children}
    </ShellRuntimeContext.Provider>
  );
};

const captureUnavailable = (unavailableReason: SpaceRefusalReasonDto | null = null): CaptureSubmitResponseDto => ({
  status: "unavailable",
  kind: null,
  message: "",
  unavailableReason,
  shellState: null,
});

const DEFAULT_PROFILE: ShellProfile = {
  initials: "",
  name: "Your profile",
};

export const useShellRuntime = (): ShellRuntimeContextValue => {
  const context = useContext(ShellRuntimeContext);

  if (!context) {
    throw new Error("ShellProvider is required.");
  }

  return context;
};
