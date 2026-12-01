import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import type {
  FacetsIpcCommandName,
  FacetsIpcEventName,
  FacetsIpcEventPayload,
  FacetsIpcRequest,
  FacetsIpcResponse,
  FacetsIpcTransport
} from "./types";
import { PublicFailureError, publicFailureFromUnknown } from "./publicFailure";

const PROJECT_DOCUMENT_COMMAND: FacetsIpcCommandName = "facets_documents_get_project_document";

const isJsonObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const decodeProjectDocumentFrame = (response: unknown): unknown => {
  if (!(response instanceof ArrayBuffer) || response.byteLength < 4) return null;
  const metadataEnd = 4 + new DataView(response).getUint32(0, true);
  let metadata: unknown;
  try {
    metadata = JSON.parse(new TextDecoder().decode(new Uint8Array(response, 4, metadataEnd - 4)));
  } catch {
    return null;
  }
  const state = new Uint8Array(response, metadataEnd);
  if (!isJsonObject(metadata)) return null;
  if (!isJsonObject(metadata.document)) return state.byteLength === 0 ? metadata : null;
  return { ...metadata, document: { ...metadata.document, state: state.byteLength === 0 ? null : state } };
};

export const createTauriIpcTransport = (): FacetsIpcTransport =>
  createTauriIpcTransportFromInvoke(tauriInvoke);

export const createTauriIpcTransportFromInvoke = (
  invoke: typeof tauriInvoke
): FacetsIpcTransport => ({
  send: async <Name extends FacetsIpcCommandName>(
    command: Name,
    request: FacetsIpcRequest<Name>
  ): Promise<FacetsIpcResponse<Name>> => {
    try {
      const response = await invoke<unknown>(command, request as Record<string, unknown> | undefined);
      return (command === PROJECT_DOCUMENT_COMMAND ? decodeProjectDocumentFrame(response) : response) as FacetsIpcResponse<Name>;
    } catch (error) {
      const failure = publicFailureFromUnknown(error);
      if (failure) {
        throw new PublicFailureError(failure);
      }
      throw error;
    }
  },
  subscribe: async <Name extends FacetsIpcEventName>(
    event: Name,
    handler: (payload: FacetsIpcEventPayload<Name>) => void
  ): Promise<() => void> => {
    const unlisten = await tauriListen<FacetsIpcEventPayload<Name>>(event, (eventPayload) => {
      handler(eventPayload.payload);
    });

    return () => {
      unlisten();
    };
  }
});
