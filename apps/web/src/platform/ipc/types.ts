import type {
  BackgroundNotificationRouteEventDto,
  BackgroundStatusDto,
  AppRuntimeUpdatedEventDto,
  AppStatusToastEventDto,
  CaptureApplyRequestEventDto,
  FilesDroppedEventDto,
  MenuShortcut,
} from "@facets/contracts";
import type { FeedbackKindDto } from "@facets/contracts/generated/command-registry";
import type { FacetsIpcCommandMap } from "@facets/contracts/generated/command-registry";
export type { FacetsIpcCommandMap } from "@facets/contracts/generated/command-registry";
import type { RuntimeStatusEventDto } from "../runtime/types";

export type FacetsIpcCommandName = keyof FacetsIpcCommandMap;

export type FacetsIpcRequest<Name extends FacetsIpcCommandName> =
  FacetsIpcCommandMap[Name]["request"];

export type FacetsIpcResponse<Name extends FacetsIpcCommandName> =
  FacetsIpcCommandMap[Name]["response"];

export interface FacetsIpcEventMap {
  "facets://open-feedback": FeedbackKindDto;
  "facets://app-runtime-updated": AppRuntimeUpdatedEventDto;
  "facets://app-status-toast": AppStatusToastEventDto;
  "facets://capture-apply-request": CaptureApplyRequestEventDto;
  "facets://files-dropped": FilesDroppedEventDto;
  "facets://flush-pending-saves": number;
  "facets://open-legal-notices": null;
  "facets://menu-shortcut": MenuShortcut;
  "facets://background-status": BackgroundStatusDto;
  "facets://background-notification-route": BackgroundNotificationRouteEventDto;
  "facets://runtime-status": RuntimeStatusEventDto;
}

export type FacetsIpcEventName = keyof FacetsIpcEventMap;

export type FacetsIpcEventPayload<Name extends FacetsIpcEventName> =
  FacetsIpcEventMap[Name];

export interface FacetsIpcTransport {
  send: <Name extends FacetsIpcCommandName>(
    command: Name,
    request: FacetsIpcRequest<Name>,
  ) => Promise<FacetsIpcResponse<Name>>;
  subscribe?: <Name extends FacetsIpcEventName>(
    event: Name,
    handler: (payload: FacetsIpcEventPayload<Name>) => void,
  ) => Promise<() => void>;
}
