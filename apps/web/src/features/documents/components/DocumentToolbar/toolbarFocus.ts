export interface ToolbarFocusItem {
  disabled?: boolean;
}

export const normalizeToolbarIndex = (index: number, count: number): number => {
  if (count <= 0) {
    return 0;
  }
  return ((index % count) + count) % count;
};

export const firstEnabledButtonIndex = <TItem extends ToolbarFocusItem>(
  groups: TItem[][],
  preferredIndex: number
): number => {
  let fallbackIndex = 0;
  let buttonIndex = 0;
  let hasFallback = false;

  for (const group of groups) {
    for (const button of group) {
      if (!button.disabled) {
        if (buttonIndex === preferredIndex) {
          return buttonIndex;
        }
        if (!hasFallback) {
          fallbackIndex = buttonIndex;
          hasFallback = true;
        }
      }
      buttonIndex += 1;
    }
  }

  return hasFallback ? fallbackIndex : 0;
};

export const findFocusableIndex = (
  refs: Array<HTMLButtonElement | null>,
  startIndex: number,
  direction: 1 | -1
): number => {
  if (refs.length === 0) {
    return 0;
  }

  let index = startIndex;
  for (let attempts = 0; attempts < refs.length; attempts += 1) {
    const button = refs[index];
    if (button && !button.disabled) {
      return index;
    }
    index = normalizeToolbarIndex(index + direction, refs.length);
  }

  return startIndex;
};
