export const reconcileNullableRecord = <T>(current: T | null, next: T | null): T | null => {
  if (next === null) {
    return null;
  }
  if (current !== null && recordsEqual(current, next)) {
    return current;
  }
  return next;
};

export const reconcileArrayByKey = <T>(
  current: T[] | null | undefined,
  next: T[],
  keyOf: (item: T) => string
): T[] => {
  if (!current || current.length === 0) {
    return next;
  }

  const currentByKey = new Map(current.map((item) => [keyOf(item), item]));
  let changed = current.length !== next.length;
  const reconciled = next.map((nextItem, index) => {
    const currentItem = currentByKey.get(keyOf(nextItem));
    if (currentItem && recordsEqual(currentItem, nextItem)) {
      if (current[index] !== currentItem) {
        changed = true;
      }
      return currentItem;
    }

    changed = true;
    return nextItem;
  });

  return changed ? reconciled : current;
};

export const recordsEqual = <T>(left: T, right: T): boolean => {
  if (left === right) {
    return true;
  }

  if (plainRecordEqual(left, right)) {
    return true;
  }

  return JSON.stringify(left) === JSON.stringify(right);
};

const plainRecordEqual = <T>(left: T, right: T): boolean => {
  if (!isPlainRecord(left) || !isPlainRecord(right)) {
    return false;
  }
  const leftKeys = Object.keys(left);
  if (leftKeys.length !== Object.keys(right).length) {
    return false;
  }
  return leftKeys.every(
    (key) => Object.prototype.hasOwnProperty.call(right, key) && Object.is(left[key], right[key])
  );
};

const isPlainRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" &&
  value !== null &&
  !Array.isArray(value) &&
  Object.getPrototypeOf(value) === Object.prototype;
