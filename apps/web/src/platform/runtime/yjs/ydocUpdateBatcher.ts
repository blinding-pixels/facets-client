export interface YdocUpdateBatcher {
  enqueue(update: Uint8Array): void;
  flush(): void;
  discard(): void;
  hasPending(): boolean;
}

interface CreateYdocUpdateBatcherOptions {
  coalesceMs: number;
  maxLatencyMs: number;
  mergeUpdates: (updates: Uint8Array[]) => Uint8Array;
  onBatch: (update: Uint8Array) => void;
}

export const createYdocUpdateBatcher = ({
  coalesceMs,
  maxLatencyMs,
  mergeUpdates,
  onBatch,
}: CreateYdocUpdateBatcherOptions): YdocUpdateBatcher => {
  let pending: Uint8Array[] = [];
  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let maxLatencyTimer: ReturnType<typeof setTimeout> | null = null;

  const clearTimers = () => {
    if (idleTimer !== null) {
      clearTimeout(idleTimer);
      idleTimer = null;
    }
    if (maxLatencyTimer !== null) {
      clearTimeout(maxLatencyTimer);
      maxLatencyTimer = null;
    }
  };

  const flush = () => {
    clearTimers();
    if (pending.length === 0) {
      return;
    }

    const batch = pending.length === 1 ? pending[0]! : mergeUpdates(pending);
    pending = [];
    onBatch(batch);
  };

  return {
    enqueue(update) {
      pending.push(update.slice());
      if (idleTimer !== null) {
        clearTimeout(idleTimer);
      }
      idleTimer = setTimeout(flush, coalesceMs);
      if (maxLatencyTimer === null) {
        maxLatencyTimer = setTimeout(flush, maxLatencyMs);
      }
    },
    flush,
    discard: () => {
      clearTimers();
      pending = [];
    },
    hasPending: () => pending.length > 0,
  };
};
