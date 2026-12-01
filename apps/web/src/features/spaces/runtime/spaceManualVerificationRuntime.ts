const MINUTE_MS = 60_000;

export const manualVerificationExpiryLabel = (expiresAtUnixMs: number, now: Date): string => {
  const remainingMs = expiresAtUnixMs - now.getTime();
  if (remainingMs <= 0) {
    return "Expired";
  }
  const minutes = Math.max(1, Math.ceil(remainingMs / MINUTE_MS));
  return minutes === 1 ? "Expires in 1 minute" : `Expires in ${minutes} minutes`;
};

export const manualVerificationExpiryChangeInstants = (expiresAtUnixMs: number, now: Date): number[] => {
  const remainingMs = expiresAtUnixMs - now.getTime();
  return remainingMs > 0 ? [expiresAtUnixMs - MINUTE_MS * (Math.ceil(remainingMs / MINUTE_MS) - 1)] : [];
};
