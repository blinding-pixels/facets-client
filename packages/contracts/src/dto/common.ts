export type Base64Bytes = string;
export type IsoTimestamp = string;
export type LocalDate = string;
export type CryptoEpoch = number;

export const ENVELOPE_KINDS = ["snapshot", "update", "control"] as const;

export type EnvelopeKindDto = (typeof ENVELOPE_KINDS)[number];
