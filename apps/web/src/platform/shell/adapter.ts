import { FACETS_CAPTURE_COMMANDS, FACETS_CAPTURE_EVENTS, FACETS_SHELL_COMMANDS, FACETS_SHELL_EVENTS } from "@facets/contracts";
import type {
  CaptureApplyRequestEventDto,
  CaptureApplyResultRequestDto,
  CaptureEventEndDto,
  CaptureEventEndRequestDto,
  CapturePreviewRequestDto,
  CapturePreviewResultDto,
  CaptureSubmitRequestDto,
  CaptureSubmitResponseDto,
  DismissShellQuickThoughtRequestDto,
  LegalPageKindDto,
  MenuShortcut,
  MarkShellNotificationReadRequestDto,
  NotificationSoundDto,
  NotificationSoundSaveRequestDto,
  AppStatusToastEventDto,
  ShellMutationResultDto
} from "@facets/contracts";
import type { FacetsIpcTransport } from "../ipc";

export interface ShellAdapter {
  completeCaptureApply: (request: CaptureApplyResultRequestDto) => Promise<void>;
  dismissQuickThought: (request: DismissShellQuickThoughtRequestDto) => Promise<ShellMutationResultDto>;
  eventEndAfterStartMoves: (request: CaptureEventEndRequestDto) => Promise<CaptureEventEndDto>;
  markNotificationRead: (request: MarkShellNotificationReadRequestDto) => Promise<ShellMutationResultDto>;
  openLegalPage?: (page: LegalPageKindDto) => Promise<boolean>;
  previewCapture: (request: CapturePreviewRequestDto) => Promise<CapturePreviewResultDto>;
  saveNotificationSound?: (request: NotificationSoundSaveRequestDto) => Promise<NotificationSoundDto>;
  submitCapture: (request: CaptureSubmitRequestDto) => Promise<CaptureSubmitResponseDto>;
  subscribeAppStatusToast: (handler: (event: AppStatusToastEventDto) => void) => Promise<() => void>;
  subscribeCaptureApplyRequest: (handler: (event: CaptureApplyRequestEventDto) => void) => Promise<() => void>;
  subscribeOpenLegalNotices?: (handler: () => void) => Promise<() => void>;
  subscribeMenuShortcut?: (handler: (shortcut: MenuShortcut) => void) => Promise<() => void>;
  subscribeNotificationRoute?: (handler: (routePath: string) => void) => Promise<() => void>;
  setMenuShortcuts?: (enabled: MenuShortcut[]) => Promise<void>;
  warmCaptureParser?: () => Promise<void>;
}

export const createShellAdapter = (ipc: FacetsIpcTransport): ShellAdapter => ({
  completeCaptureApply: (request) => ipc.send(FACETS_CAPTURE_COMMANDS.applyViaShellResult, request),
  dismissQuickThought: (request) => ipc.send(FACETS_SHELL_COMMANDS.dismissQuickThought, { request }),
  eventEndAfterStartMoves: (request) => ipc.send(FACETS_CAPTURE_COMMANDS.eventEndAfterStartMoves, { request }),
  markNotificationRead: (request) => ipc.send(FACETS_SHELL_COMMANDS.markNotificationRead, { request }),
  openLegalPage: (page) => ipc.send(FACETS_SHELL_COMMANDS.openLegalPage, { page }),
  previewCapture: (request) => ipc.send(FACETS_CAPTURE_COMMANDS.preview, { request }),
  saveNotificationSound: (request) => ipc.send(FACETS_SHELL_COMMANDS.saveNotificationSound, { request }),
  submitCapture: (request) => ipc.send(FACETS_CAPTURE_COMMANDS.submit, { request }),
  warmCaptureParser: () => ipc.send(FACETS_CAPTURE_COMMANDS.warmParser, undefined),
  subscribeAppStatusToast: async (handler) => {
    if (!ipc.subscribe) {
      return () => undefined;
    }

    return ipc.subscribe(FACETS_SHELL_EVENTS.appStatusToast, (event) => {
      handler(event);
    });
  },
  subscribeCaptureApplyRequest: async (handler) => {
    if (!ipc.subscribe) {
      return () => undefined;
    }

    return ipc.subscribe(FACETS_CAPTURE_EVENTS.applyRequest, (event) => {
      handler(event);
    });
  },
  subscribeOpenLegalNotices: async (handler) => {
    if (!ipc.subscribe) {
      return () => undefined;
    }

    return ipc.subscribe(FACETS_SHELL_EVENTS.openLegalNotices, () => {
      handler();
    });
  },
  setMenuShortcuts: (enabled) => ipc.send(FACETS_SHELL_COMMANDS.setMenuShortcuts, { request: { enabled } }),
  subscribeMenuShortcut: async (handler) => ipc.subscribe ? ipc.subscribe(FACETS_SHELL_EVENTS.menuShortcut, handler) : () => undefined,
  subscribeNotificationRoute: async (handler) =>
    ipc.subscribe ? ipc.subscribe(FACETS_SHELL_EVENTS.backgroundNotificationRoute, (event) => handler(event.routePath)) : () => undefined,
});
