import * as Y from "yjs";
import { createClientMutationId } from "../clientMutationIds";
import { encodeYdocUpdate } from "./ydocUpdateEncoding";
import { createYdocUpdateBatcher } from "./ydocUpdateBatcher";

export const PROVIDER_ORIGIN = Symbol("host-ydoc-provider");
export const OPAQUE_YDOC_SNAPSHOT_ENCODING = "y-update-v1";
export const OPAQUE_YDOC_UPDATE_IDLE_FLUSH_MS = 150;
export const OPAQUE_YDOC_UPDATE_MAX_LATENCY_MS = 300;
const INITIAL_RETRY_MS = 1_000;
const MAX_RETRY_MS = 30_000;
const LOCKED_STORE_REASON = "local-store-not-open";
const LOCKED_STORE_REASONS: ReadonlySet<string | null | undefined> = new Set(["local-store-locked", LOCKED_STORE_REASON]);
const SPACE_RETRACTED_REASON = "space-local-work-retracted";
export const PENDING_SAVES_BEFORE_CLOSE_MAX_WAIT_MS = 2_000;

export interface PendingLocalSaveRegistration {
  spaceId: string;
  documentId?: string;
  settleBeforeClose: () => Promise<void>;
  discardForAuthorityLoss: (reason: string) => void;
}

const livePersistences = new Set<PendingLocalSaveRegistration>();

export const registerPendingLocalSaves = (registration: PendingLocalSaveRegistration): (() => void) => {
  livePersistences.add(registration);
  return () => {
    livePersistences.delete(registration);
  };
};

export const discardUnconfirmedYdocSavesOnAuthorityLoss = (): void => {
  for (const persistence of [...livePersistences]) persistence.discardForAuthorityLoss(LOCKED_STORE_REASON);
};

export const discardUnconfirmedYdocSavesForRetractedSpaces = (spaceIds: readonly string[]): void => {
  const retracted = new Set(spaceIds);
  for (const persistence of [...livePersistences]) {
    if (retracted.has(persistence.spaceId)) persistence.discardForAuthorityLoss(SPACE_RETRACTED_REASON);
  }
};

export const settlePendingYdocSavesBeforeClose = async (bounded = true): Promise<void> => {
  const settled = Promise.allSettled([...livePersistences].map((persistence) => persistence.settleBeforeClose()));
  if (!bounded) {
    await settled;
    return;
  }
  let boundTimer: ReturnType<typeof setTimeout> | undefined;
  const bound = new Promise<void>((resolve) => {
    boundTimer = setTimeout(resolve, PENDING_SAVES_BEFORE_CLOSE_MAX_WAIT_MS);
  });
  await Promise.race([settled, bound]);
  clearTimeout(boundTimer);
};

export type OpaqueYdocPersistenceStatus =
  | { kind: "confirmed" }
  | { kind: "pending"; queued: number }
  | { kind: "failed"; reason: string; queued: number }
  | { kind: "denied"; reason: string };

export class OpaqueYdocSaveDeniedError extends Error {
  constructor(readonly reason: string) {
    super(reason);
    this.name = "OpaqueYdocSaveDeniedError";
  }
}

export interface OpaqueYdocMutationResultLike {
  status: "applied" | "replayed" | "denied" | "unavailable";
  version: string | null;
  unavailableReason: string | null;
}

export interface OpaqueYdocLike {
  state: Uint8Array | null;
}

export interface OpaqueYdocSaveRequest {
  documentId: string;
  clientMutationId: string;
  snapshotEncoding: typeof OPAQUE_YDOC_SNAPSHOT_ENCODING;
  update: string;
}

export interface OpaqueYdocReloadResult<TDocument extends OpaqueYdocLike> {
  document: TDocument | null;
  unavailableReason: string | null;
}

export interface OpaqueYdocPersistenceAdapter<TScope, TDocument extends OpaqueYdocLike, TMutationResult extends OpaqueYdocMutationResultLike> {
  save(scope: TScope, request: OpaqueYdocSaveRequest): Promise<TMutationResult>;
  reload(scope: TScope, documentId: string): Promise<OpaqueYdocReloadResult<TDocument>>;
}

export interface CreateOpaqueYdocPersistenceOptions<TScope, TDocument extends OpaqueYdocLike, TMutationResult extends OpaqueYdocMutationResultLike> {
  adapter: OpaqueYdocPersistenceAdapter<TScope, TDocument, TMutationResult>;
  scope: TScope;
  spaceId: string;
  documentId: string;
  saveMutationIdPrefix: string;
  onSaveSuccess?: (response: TMutationResult, sourceDoc: Y.Doc | null) => void;
  onDenied?: (reason: string) => void;
  pendingWorkBeforeClose?: () => Promise<unknown>;
  onDiscard?: () => void;
}

export interface OpaqueYdocPersistence<TDocument extends OpaqueYdocLike> {
  attach(doc: Y.Doc): Promise<TDocument>;
  detach(): void;
  flushed(): Promise<void>;
  discardUnconfirmed(): void;
  status(): OpaqueYdocPersistenceStatus;
  subscribe(observer: () => void): () => void;
}

export const createOpaqueYdocPersistence = <TScope, TDocument extends OpaqueYdocLike, TMutationResult extends OpaqueYdocMutationResultLike>({
  adapter, scope, spaceId, documentId, saveMutationIdPrefix, onSaveSuccess, onDenied, pendingWorkBeforeClose, onDiscard
}: CreateOpaqueYdocPersistenceOptions<TScope, TDocument, TMutationResult>): OpaqueYdocPersistence<TDocument> => {
  const queue: { update: Uint8Array; clientMutationId: string }[] = [];
  const observers = new Set<() => void>();
  const flushWaiters = new Set<{ resolve: () => void; reject: (error: Error) => void }>();
  let deniedReason: string | null = null;
  let currentStatus: OpaqueYdocPersistenceStatus = { kind: "confirmed" };
  let sourceDoc: Y.Doc | null = null;
  let detached = false;
  let draining = false;
  let retryMs = INITIAL_RETRY_MS;
  let retryTimer: ReturnType<typeof setTimeout> | null = null;

  const unconfirmedCount = () => queue.length + (batcher.hasPending() ? 1 : 0);

  const flushed = () => {
    if (deniedReason === null) batcher.flush();
    if (deniedReason !== null) {
      return Promise.reject(new OpaqueYdocSaveDeniedError(deniedReason));
    }
    return unconfirmedCount() === 0
      ? Promise.resolve()
      : new Promise<void>((resolve, reject) => {
          flushWaiters.add({ resolve, reject });
        });
  };

  const registration: PendingLocalSaveRegistration = {
    spaceId,
    documentId,
    settleBeforeClose: async () => {
      await pendingWorkBeforeClose?.();
      const settled = flushed().catch(() => undefined);
      void drain();
      await settled;
    },
    discardForAuthorityLoss: (reason: string) => {
      livePersistences.delete(registration);
      cancelRetry();
      batcher.discard();
      queue.length = 0;
      sourceDoc?.off("update", handler);
      sourceDoc = null;
      deniedReason ??= reason;
      publish({ kind: "denied", reason: deniedReason });
      onDiscard?.();
    }
  };
  livePersistences.add(registration);

  const releaseWhenDetachedAndSettled = () => {
    if (!detached || (deniedReason === null && unconfirmedCount() > 0)) return;
    livePersistences.delete(registration);
  };

  const publish = (status: OpaqueYdocPersistenceStatus) => {
    currentStatus = status;
    releaseWhenDetachedAndSettled();
    for (const observer of observers) observer();
    if (deniedReason !== null) {
      const denial = new OpaqueYdocSaveDeniedError(deniedReason);
      for (const waiter of flushWaiters) waiter.reject(denial);
      flushWaiters.clear();
      return;
    }
    if (unconfirmedCount() === 0) {
      for (const waiter of flushWaiters) waiter.resolve();
      flushWaiters.clear();
    }
  };

  const cancelRetry = () => {
    if (retryTimer !== null) clearTimeout(retryTimer);
    retryTimer = null;
  };

  const fail = (reason: string) => {
    publish({ kind: "failed", reason, queued: unconfirmedCount() });
    cancelRetry();
    retryTimer = setTimeout(() => {
      retryTimer = null;
      void drain();
    }, retryMs);
    retryMs = Math.min(retryMs * 2, MAX_RETRY_MS);
  };

  const refuse = (reason: string) => {
    cancelRetry();
    deniedReason = reason;
    batcher.discard();
    queue.length = 0;
    publish({ kind: "denied", reason });
    onDenied?.(reason);
  };

  const drain = async () => {
    if (draining || queue.length === 0 || deniedReason !== null) return;
    cancelRetry();
    draining = true;
    try {
      while (queue.length > 0) {
        const head = queue[0]!;
        publish({ kind: "pending", queued: unconfirmedCount() });
        let response: TMutationResult;
        try {
          response = await adapter.save(scope, {
            documentId,
            clientMutationId: head.clientMutationId,
            snapshotEncoding: OPAQUE_YDOC_SNAPSHOT_ENCODING,
            update: encodeYdocUpdate(head.update)
          });
        } catch {
          if (deniedReason === null) fail("document-save-request-failed");
          return;
        }
        if (deniedReason !== null) return;
        if (response?.status === "applied" || response?.status === "replayed") {
          queue.shift();
          retryMs = INITIAL_RETRY_MS;
          onSaveSuccess?.(response, sourceDoc);
        } else if (response?.status === "denied" || LOCKED_STORE_REASONS.has(response?.unavailableReason)) {
          refuse(response.unavailableReason ?? "document-save-denied");
          return;
        } else {
          fail(response?.unavailableReason ?? "document-save-unavailable");
          return;
        }
      }
      publish(unconfirmedCount() === 0
        ? { kind: "confirmed" }
        : { kind: "pending", queued: unconfirmedCount() });
    } finally {
      draining = false;
    }
  };

  const batcher = createYdocUpdateBatcher({
    coalesceMs: OPAQUE_YDOC_UPDATE_IDLE_FLUSH_MS,
    maxLatencyMs: OPAQUE_YDOC_UPDATE_MAX_LATENCY_MS,
    mergeUpdates: (updates) => Y.mergeUpdates(updates),
    onBatch: (update) => {
      queue.push({ update, clientMutationId: createClientMutationId(saveMutationIdPrefix) });
      publish(currentStatus.kind === "failed"
        ? { ...currentStatus, queued: unconfirmedCount() }
        : { kind: "pending", queued: unconfirmedCount() });
      void drain();
    }
  });

  const handler = (update: Uint8Array, origin: unknown) => {
    if (origin === PROVIDER_ORIGIN || deniedReason !== null) return;
    batcher.enqueue(update);
    publish(currentStatus.kind === "failed"
      ? { ...currentStatus, queued: unconfirmedCount() }
      : { kind: "pending", queued: unconfirmedCount() });
  };

  return {
    async attach(doc) {
      if (sourceDoc) throw new Error("ydoc-provider-already-attached");
      sourceDoc = doc;
      await Promise.allSettled([...livePersistences]
        .filter((earlier) => earlier !== registration && earlier.documentId === documentId)
        .map((earlier) => earlier.settleBeforeClose()));
      try {
        const loaded = await adapter.reload(scope, documentId);
        if (!loaded.document || loaded.unavailableReason) {
          throw new Error(loaded.unavailableReason ?? "document-load-unavailable");
        }
        if (loaded.document.state !== null) Y.applyUpdate(doc, loaded.document.state, PROVIDER_ORIGIN);
        if (!detached) doc.on("update", handler);
        return loaded.document;
      } catch (error) {
        sourceDoc = null;
        throw error;
      }
    },
    detach() {
      detached = true;
      sourceDoc?.off("update", handler);
      sourceDoc = null;
      batcher.flush();
      releaseWhenDetachedAndSettled();
      void drain();
    },
    flushed,
    discardUnconfirmed: () => registration.discardForAuthorityLoss(LOCKED_STORE_REASON),
    status: () => currentStatus,
    subscribe(observer) {
      observers.add(observer);
      return () => { observers.delete(observer); };
    }
  };
};
