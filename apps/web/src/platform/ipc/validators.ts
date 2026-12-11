import { facetsIpcResponseSchemas } from "@facets/contracts/generated/validators";
import type { FacetsIpcCommandName, FacetsIpcResponse } from "./types";

const forbiddenSecretFieldPattern = /secret|password|phrase|privateKey|wrapSecret|exporter/i;

const allowedSecretFieldPaths: Partial<Record<FacetsIpcCommandName, ReadonlySet<string>>> = {
  facets_account_query_status: new Set(["recoveryPhrase"]),
  facets_files_share_links: new Set(["links.*.hasPassword"])
};

export class IpcResponseValidationError extends Error {
  constructor(
    readonly command: FacetsIpcCommandName,
    readonly dtoName: string,
    readonly issueCount: number
  ) {
    super("That didn't work. Try again.");
    this.name = "IpcResponseValidationError";
  }
}

export const validateIpcResponse = <Name extends FacetsIpcCommandName>(
  command: Name,
  response: unknown
): FacetsIpcResponse<Name> => {
  const validator = facetsIpcResponseSchemas[command];
  const secretFieldCount = countForbiddenSecretFields(response, allowedSecretFieldPaths[command] ?? new Set());
  const result = validator.schema.safeParse(response);
  const issueCount = secretFieldCount + (result.success ? 0 : result.error.issues.length);
  if (!result.success || secretFieldCount > 0) {
    throw new IpcResponseValidationError(command, validator.name, issueCount);
  }
  return result.data as FacetsIpcResponse<Name>;
};

const countForbiddenSecretFields = (
  value: unknown,
  allowedPaths: ReadonlySet<string>,
  path: string[] = []
): number => {
  if (Array.isArray(value)) {
    return value.reduce<number>(
      (count, item, index) => count + countForbiddenSecretFields(item, allowedPaths, [...path, String(index)]),
      0
    );
  }

  if (!isRecord(value)) {
    return 0;
  }

  let count = 0;
  for (const [key, nested] of Object.entries(value)) {
    const keyPath = [...path, key];
    if (forbiddenSecretFieldPattern.test(key) && !allowedPaths.has(keyPath.map((part) => (/^\d+$/.test(part) ? "*" : part)).join("."))) {
      count += 1;
    }
    count += countForbiddenSecretFields(nested, allowedPaths, keyPath);
  }
  return count;
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !ArrayBuffer.isView(value);
