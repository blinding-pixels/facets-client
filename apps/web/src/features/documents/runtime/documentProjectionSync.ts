interface DocumentProjectionSyncSchedulerOptions<Document> {
  currentDocument: () => Document | null;
  isDisposed: () => boolean;
  sync: (doc: Document) => void;
}

export const changedTypesIncludeProjectionOwner = (
  changedParentTypes: ReadonlyMap<unknown, unknown>,
  projectionOwners: readonly unknown[],
): boolean => {
  return projectionOwners.some((owner) => changedParentTypes.has(owner));
};

export const createDocumentProjectionSyncScheduler = <Document>({
  currentDocument,
  isDisposed,
  sync,
}: DocumentProjectionSyncSchedulerOptions<Document>): (() => void) => {
  let queued = false;

  return () => {
    if (queued) {
      return;
    }
    queued = true;
    queueMicrotask(() => {
      queued = false;
      const doc = currentDocument();
      if (isDisposed() || !doc) {
        return;
      }
      sync(doc);
    });
  };
};
