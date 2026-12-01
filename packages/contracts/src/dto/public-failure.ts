import { z } from "zod";

export const PUBLIC_FAILURE_VERSION = 1 as const;

export const publicFailureCodes = [
  "invalid-request",
  "access-denied",
  "host-unavailable",
  "payload-too-large",
  "internal-error",
  "locked",
  "not-ready"
] as const;

export type PublicFailureCode = (typeof publicFailureCodes)[number];

export const publicFailureSchema = z.object({
  version: z.literal(PUBLIC_FAILURE_VERSION),
  code: z.enum(publicFailureCodes),
  correlationId: z.string().regex(/^fct-failure-v1-[0-9a-f]{32}$/)
}).strict();

export type PublicFailureDto = z.infer<typeof publicFailureSchema>;
