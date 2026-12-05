import { FACETS_DOCUMENTS_COMMANDS } from "@facets/contracts";
import type {
  FacetsIpcCommandName,
  FacetsIpcEventName,
  FacetsIpcEventPayload,
  FacetsIpcRequest,
  FacetsIpcResponse,
  FacetsIpcTransport
} from "../platform/ipc";
import { PublicFailureError, publicFailureFromUnknown } from "../platform/ipc/publicFailure";
import { decodeYdocUpdate } from "../platform/runtime/yjs/ydocUpdateEncoding";

interface NativeMessageHandler {
  postMessage: (message: { command: string; request: string }) => Promise<unknown>;
}

declare global {
  interface Window {
    webkit?: { messageHandlers?: { facets?: NativeMessageHandler } };
    __facetsNative?: { emit: (eventName: string, payloadJson: string) => void };
  }
}

type EventHandler = (payload: unknown) => void;

const isJsonObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const parseReply = (reply: unknown): unknown =>
  typeof reply === "string" && reply !== "" ? JSON.parse(reply) : null;

const withYdocBytes = (response: unknown): unknown => {
  if (!isJsonObject(response) || !isJsonObject(response.document) || typeof response.document.state !== "string") {
    return response;
  }
  const state = decodeYdocUpdate(response.document.state);
  return { ...response, document: { ...response.document, state: state.byteLength === 0 ? null : state } };
};

const hostFailure = (error: unknown): unknown => {
  const message = error instanceof Error ? error.message : error;
  if (typeof message !== "string") return error;
  try {
    const failure = publicFailureFromUnknown(JSON.parse(message));
    return failure ? new PublicFailureError(failure) : error;
  } catch {
    return error;
  }
};

const nativeHost = (): NativeMessageHandler => {
  const host = window.webkit?.messageHandlers?.facets;
  if (!host) throw new Error("The Facets host is unavailable.");
  return host;
};

export const requestNativeDocument = async (): Promise<unknown> =>
  parseReply(await nativeHost().postMessage({ command: "facets_editor_document", request: "null" }));

export const createNativeIpcTransport = (): FacetsIpcTransport => {
  const handlers = new Map<string, Set<EventHandler>>();
  window.__facetsNative = {
    emit: (eventName, payloadJson) => {
      const payload = parseReply(payloadJson);
      handlers.get(eventName)?.forEach((handler) => handler(payload));
    }
  };

  return {
    send: async <Name extends FacetsIpcCommandName>(
      command: Name,
      request: FacetsIpcRequest<Name>
    ): Promise<FacetsIpcResponse<Name>> => {
      const host = nativeHost();
      let reply: unknown;
      try {
        reply = await host.postMessage({ command, request: JSON.stringify(request ?? null) });
      } catch (error) {
        throw hostFailure(error);
      }
      const response = parseReply(reply);
      if (response === null) return undefined as FacetsIpcResponse<Name>;
      return (command === FACETS_DOCUMENTS_COMMANDS.getProjectDocument ? withYdocBytes(response) : response) as FacetsIpcResponse<Name>;
    },
    subscribe: async <Name extends FacetsIpcEventName>(
      event: Name,
      handler: (payload: FacetsIpcEventPayload<Name>) => void
    ): Promise<() => void> => {
      const registered = handler as EventHandler;
      const subscribers = handlers.get(event) ?? new Set<EventHandler>();
      subscribers.add(registered);
      handlers.set(event, subscribers);
      return () => {
        subscribers.delete(registered);
      };
    }
  };
};
