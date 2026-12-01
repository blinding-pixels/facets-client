import {
  isCancelledError,
  type Query,
  type QueryCache,
  type QueryClient,
  type QueryFilters,
} from "@tanstack/react-query";

interface QueuedHostReread {
  supersededRead: Promise<unknown>;
  reread: Promise<void>;
}

const queuedHostRereads = new WeakMap<Query, QueuedHostReread>();

export const queueHostQueryReread = (
  query: Query,
  reread: () => Promise<void> | undefined,
): Promise<void> => {
  const queued = queuedHostRereads.get(query);
  if (queued) {
    return queued.reread;
  }
  const followUp = () => {
    queuedHostRereads.delete(query);
    return reread();
  };
  const supersededRead = query.promise ?? Promise.resolve();
  const next = { supersededRead, reread: supersededRead.then(followUp, followUp) };
  queuedHostRereads.set(query, next);
  return next.reread;
};

export const awaitHostQueryReread = async (
  queryClient: QueryClient,
  ...filters: QueryFilters[]
): Promise<boolean> => {
  const cache = queryClient.getQueryCache();
  const queries = filters.flatMap((filter) => cache.findAll(filter));
  const landed = await Promise.all(queries.map((query) => awaitCurrentRead(cache, query)));
  return landed.every(Boolean);
};

const awaitCurrentRead = async (cache: QueryCache, query: Query): Promise<boolean> => {
  const wasLoaded = query.state.status !== "pending";
  let followedReplacement = false;
  const queuedAtStart = queuedHostRereads.get(query);
  if (queuedAtStart) {
    followedReplacement = true;
    await queuedAtStart.supersededRead.then(undefined, () => undefined);
  }

  for (;;) {
    if (!isCached(cache, query)) {
      return !query.isActive();
    }
    const read = query.state.fetchStatus === "idle" ? undefined : query.promise;
    if (!read) {
      return query.state.status !== "error" && !(wasLoaded && query.state.status === "pending");
    }
    const outcome = await read.then(
      () => ({ kind: "landed" as const, queuedWhileReading: queuedHostRereads.get(query) }),
      (error: unknown) => ({
        kind: isCancelledError(error) ? ("cancelled" as const) : ("failed" as const),
        queuedWhileReading: undefined,
      }),
    );
    if (outcome.kind === "cancelled") {
      continue;
    }
    if (outcome.kind === "landed" && outcome.queuedWhileReading && !followedReplacement) {
      followedReplacement = true;
      await outcome.queuedWhileReading.reread.then(undefined, () => undefined);
      continue;
    }
    return outcome.kind === "landed" && isCached(cache, query) && query.state.status === "success";
  }
};

const isCached = (cache: QueryCache, query: Query): boolean => cache.get(query.queryHash) === query;
