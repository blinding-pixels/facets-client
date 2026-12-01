import { publicFailureSchema, type PublicFailureDto } from "@facets/contracts";

const safeFailureCopy: Record<PublicFailureDto["code"], string> = {
  "invalid-request": "Facets couldn't do that.",
  "access-denied": "You don't have access to do that.",
  "host-unavailable": "Your data isn't available right now. Try again.",
  "payload-too-large": "That's too large for Facets to handle in one step.",
  "internal-error": "Facets couldn't do that. Try again.",
  locked: "Unlock Facets to continue.",
  "not-ready": "Facets is still opening your data. Try again in a moment."
};

export class PublicFailureError extends Error {
  readonly failure: PublicFailureDto;

  constructor(failure: PublicFailureDto) {
    super(publicFailureMessage(failure));
    this.name = "PublicFailureError";
    this.failure = failure;
  }
}

export const publicFailureMessage = (failure: PublicFailureDto): string =>
  safeFailureCopy[failure.code];

export const publicFailureFromUnknown = (value: unknown): PublicFailureDto | null => {
  const direct = publicFailureSchema.safeParse(value);
  if (direct.success) {
    return direct.data;
  }
  if (typeof value === "object" && value !== null && "failure" in value) {
    const nested = publicFailureSchema.safeParse(value.failure);
    return nested.success ? nested.data : null;
  }
  return null;
};

export const publicFailureMessageFromUnknown = (value: unknown): string | null => {
  const failure = value instanceof PublicFailureError
    ? value.failure
    : publicFailureFromUnknown(value);
  return failure ? publicFailureMessage(failure) : null;
};
