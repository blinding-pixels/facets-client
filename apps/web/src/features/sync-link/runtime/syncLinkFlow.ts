import type {
  CreateSyncLinkChallengeRequestDto,
  PollSyncLinkOutcomeResultDto,
  SyncLinkChallengeDto,
  SyncLinkChallengeResultDto,
  SyncLinkUnavailableReasonDto,
} from "@facets/contracts";
import type { RefObject } from "react";

export type SyncLinkFlowOutcome =
  | { status: "completed"; challenge: SyncLinkChallengeDto }
  | { status: "cancelled" }
  | { status: "unavailable"; reason?: SyncLinkUnavailableReasonDto | null };

export interface SyncLinkFlowState {
  inFlight: boolean;
  challenge: SyncLinkChallengeDto | null;
  outcome: SyncLinkFlowOutcome | null;
}

export interface StartSyncLinkFlowRequest {
  openRequest: CreateSyncLinkChallengeRequestDto;
  onChallengeReady?: (challenge: SyncLinkChallengeDto) => void;
}

export type StartSyncLinkFlow = (
  request: StartSyncLinkFlowRequest,
) => Promise<SyncLinkFlowOutcome>;

export interface SyncLinkFlowOperations {
  openSyncLink: (
    request: CreateSyncLinkChallengeRequestDto,
  ) => Promise<SyncLinkChallengeResultDto>;
  pollSyncLinkOutcome: (request: {
    linkChallengeId: string;
  }) => Promise<PollSyncLinkOutcomeResultDto>;
  subscribeSyncLinkChanges: (onChange: () => void) => Promise<() => void>;
}

interface RunSyncLinkFlowRequest extends SyncLinkFlowOperations {
  openRequest: CreateSyncLinkChallengeRequestDto;
  signal: AbortSignal;
  onChallengeReady?: (challenge: SyncLinkChallengeDto) => void;
}

export const runSyncLinkFlow = async ({
  onChallengeReady,
  openRequest,
  openSyncLink,
  pollSyncLinkOutcome,
  signal,
  subscribeSyncLinkChanges,
}: RunSyncLinkFlowRequest): Promise<SyncLinkFlowOutcome> => {
  if (signal.aborted) {
    return { status: "cancelled" };
  }

  const response = await openSyncLink(openRequest);
  if (signal.aborted) {
    return { status: "cancelled" };
  }
  if (response.status !== "ready" || !response.challenge) {
    return {
      status: "unavailable",
      reason: response.unavailableReason,
    };
  }

  const challenge = response.challenge;
  onChallengeReady?.(challenge);

  let changed = false;
  let wake = () => {};
  const unsubscribe = await subscribeSyncLinkChanges(() => {
    changed = true;
    wake();
  });
  signal.addEventListener("abort", () => wake(), { once: true });
  try {
    for (;;) {
      if (signal.aborted) {
        return { status: "cancelled" };
      }
      changed = false;
      const outcome = await pollSyncLinkOutcome({
        linkChallengeId: challenge.linkChallengeId,
      });
      if (signal.aborted) {
        return { status: "cancelled" };
      }
      if (outcome.status === "completed") {
        return { status: "completed", challenge };
      }
      if (outcome.status !== "pending") {
        return { status: "unavailable", reason: outcome.unavailableReason };
      }
      if (!changed) {
        await new Promise<void>((resolve) => {
          wake = resolve;
        });
      }
    }
  } finally {
    unsubscribe();
  }
};

export const isCurrentSyncLink = (
  syncLinkAbortRef: RefObject<AbortController | null>,
  syncLinkAbort: AbortController,
): boolean =>
  syncLinkAbortRef.current === syncLinkAbort && !syncLinkAbort.signal.aborted;
