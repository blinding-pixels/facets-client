import { FACETS_RUNTIME_COMMANDS, FACETS_SHELL_COMMANDS, FACETS_SHELL_EVENTS } from "@facets/contracts";
import type { FeedbackKindDto, FeedbackSendRequestDto, FeedbackSendResultDto, ProblemReportBundleDto } from "@facets/contracts/generated/command-registry";
import type { FacetsIpcTransport } from "../ipc";

export interface FeedbackAdapter {
  prepareProblemReport(title: string): Promise<ProblemReportBundleDto>;
  sendReport(request: FeedbackSendRequestDto): Promise<FeedbackSendResultDto>;
  subscribeOpen(handler: (kind: FeedbackKindDto) => void): Promise<() => void>;
}

export const createFeedbackAdapter = (ipc: FacetsIpcTransport): FeedbackAdapter => ({
  prepareProblemReport: (title) => ipc.send(FACETS_RUNTIME_COMMANDS.diagnosticsPrepareProblemReport, { request: { title } }),
  sendReport: (request) => ipc.send(FACETS_SHELL_COMMANDS.sendFeedback, { request }),
  subscribeOpen: async (handler) => ipc.subscribe ? ipc.subscribe(FACETS_SHELL_EVENTS.openFeedback, handler) : () => undefined
});
