import { parseIso } from "./dates";

export const compareIsoAsc = (left: string | null | undefined, right: string | null | undefined): number => {
  const leftTime = parseIso(left)?.getTime() ?? Number.POSITIVE_INFINITY;
  const rightTime = parseIso(right)?.getTime() ?? Number.POSITIVE_INFINITY;
  if (leftTime !== rightTime) {
    return leftTime - rightTime;
  }
  return String(left ?? "").localeCompare(String(right ?? ""));
};

export const compareIsoDesc = (left: string | null | undefined, right: string | null | undefined): number => {
  const leftTime = parseIso(left)?.getTime() ?? Number.NEGATIVE_INFINITY;
  const rightTime = parseIso(right)?.getTime() ?? Number.NEGATIVE_INFINITY;
  if (leftTime !== rightTime) {
    return rightTime - leftTime;
  }
  return String(right ?? "").localeCompare(String(left ?? ""));
};

export const compareByIsoThenId = (
  leftIso: string | null | undefined,
  rightIso: string | null | undefined,
  leftId: string,
  rightId: string
): number => compareIsoAsc(leftIso, rightIso) || leftId.localeCompare(rightId);
