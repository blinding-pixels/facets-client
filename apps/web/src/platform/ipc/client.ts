import { beginReadObservation, settleReadObservation } from "../observability/performanceMeasurements";
import { createTauriIpcTransport } from "./tauri";
import {
  configureDiagnosticsReporter,
  reportIpcDtoInvalid,
  reportIpcRejectedInvoke,
  reportIpcUndefinedResponse
} from "../observability";
import type { FacetsIpcCommandName, FacetsIpcRequest, FacetsIpcResponse, FacetsIpcTransport } from "./types";
import { IpcResponseValidationError, validateIpcResponse } from "./validators";

const DIAGNOSTICS_RECORD_COMMAND: FacetsIpcCommandName = "facets_diagnostics_record_web_event";

export const createFacetsIpcClient = (transport: FacetsIpcTransport = createTauriIpcTransport()): FacetsIpcTransport => {
  configureDiagnosticsReporter(async (event) => {
    await transport.send(DIAGNOSTICS_RECORD_COMMAND, { event });
  });

  return {
    send: async <Name extends FacetsIpcCommandName>(
      command: Name,
      request: FacetsIpcRequest<Name>
    ): Promise<FacetsIpcResponse<Name>> => {
      const startedAt = __FACETS_PERF_OBSERVERS__ ? performance.now() : 0;
      const observation = beginReadObservation(command);

      try {
        const response = await transport.send(command, request);

        if (command !== DIAGNOSTICS_RECORD_COMMAND && response === undefined) {
          void reportIpcUndefinedResponse(command, startedAt);
        }
        try {
          const validated = validateIpcResponse(command, response);
          settleReadObservation(observation, { response: validated });
          return validated;
        } catch (error) {
          if (command !== DIAGNOSTICS_RECORD_COMMAND && error instanceof IpcResponseValidationError) {
            void reportIpcDtoInvalid(command, startedAt, "ipc-json-dto-invalid");
          }
          throw error;
        }
      } catch (error) {
        settleReadObservation(observation, { error });
        if (command !== DIAGNOSTICS_RECORD_COMMAND && !(error instanceof IpcResponseValidationError)) {
          void reportIpcRejectedInvoke(command, startedAt, error, "ipc-json-invoke");
        }

        throw error;
      }
    },
    subscribe: transport.subscribe
  };
};
