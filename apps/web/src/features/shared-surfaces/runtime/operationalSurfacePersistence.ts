import type { SpaceOperationalMutationDto, SpaceOperationalSurfaceMutationResultDto } from "@facets/contracts";
import type { SharedSurfacesAdapter } from "../../../platform/shared-surfaces";
import { createClientMutationId } from "../../../platform/runtime/clientMutationIds";
import { registerPendingLocalSaves } from "../../../platform/runtime/yjs/opaqueYdocPersistence";

export const createOperationalSurfacePersistence = ({ adapter, spaceId, onDiscarded }: {
  adapter: SharedSurfacesAdapter;
  spaceId: string;
  onDiscarded?: () => void;
}) => {
  let sendChain: Promise<void> = Promise.resolve();
  let detaching: Promise<void> | null = null;
  let discarded = false;
  const inFlight = new Set<Promise<SpaceOperationalSurfaceMutationResultDto>>();
  const pendingRejections = new Set<(error: Error) => void>();
  const discardedError = () => new Error("operational-surface-discarded");

  const flushed = async (): Promise<void> => {
    while (inFlight.size > 0) {
      await Promise.allSettled([...inFlight]);
    }
  };

  const discard = (): void => {
    if (discarded) return;
    discarded = true;
    unregister();
    for (const reject of pendingRejections) reject(discardedError());
    pendingRejections.clear();
    onDiscarded?.();
  };

  const unregister = registerPendingLocalSaves({
    spaceId,
    settleBeforeClose: flushed,
    discardForAuthorityLoss: discard
  });

  return {
    apply(mutation: SpaceOperationalMutationDto): Promise<SpaceOperationalSurfaceMutationResultDto> {
      if (discarded || detaching) return Promise.reject(discardedError());
      const clientMutationId = createClientMutationId("operational-save");
      const send = sendChain.then(() => {
        if (discarded) throw discardedError();
        return adapter.applyMutation({ spaceId, clientMutationId, mutation });
      });
      sendChain = send.then(() => undefined, () => undefined);
      const applying = new Promise<SpaceOperationalSurfaceMutationResultDto>((resolve, reject) => {
        pendingRejections.add(reject);
        send.then(resolve, reject).finally(() => pendingRejections.delete(reject));
      });
      inFlight.add(applying);
      void applying.then(() => inFlight.delete(applying), () => inFlight.delete(applying));
      return applying;
    },
    flushed,
    discardUnconfirmed: discard,
    detach(): Promise<void> {
      detaching ??= flushed().then(unregister);
      return detaching;
    }
  };
};

export type OperationalSurfacePersistence = ReturnType<typeof createOperationalSurfacePersistence>;
