export const normalizeSafeLinkHref = (href: string): string | null => {
  const trimmed = href.trim();
  if (trimmed.length === 0 || containsAsciiControlCharacter(trimmed)) {
    return null;
  }

  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol === "https:" || parsed.protocol === "mailto:") {
      return parsed.toString();
    }
  } catch {
    return null;
  }

  return null;
};

const containsAsciiControlCharacter = (value: string): boolean => {
  for (let index = 0; index < value.length; index += 1) {
    if (value.charCodeAt(index) <= 0x1f) {
      return true;
    }
  }
  return false;
};
