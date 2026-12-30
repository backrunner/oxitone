import type { BuildFailure } from "esbuild";
import { ErrorCode, OxitoneError, type DocumentView } from "@oxitone/protocol";

/** esbuild reports the plugin's throw site. Preserve the parser's original source position. */
export function diagnostic(
  error: unknown,
  files?: ReadonlyMap<string, string>,
): NonNullable<DocumentView["diagnostic"]> {
  const detail: unknown = (error as Partial<BuildFailure> | undefined)?.errors?.[0]?.detail;
  const cause = OxitoneError.isOxitoneError(detail) && detail.code === ErrorCode.DraftInvalid ? detail : error;
  const code = OxitoneError.isOxitoneError(cause) ? cause.code : ErrorCode.DraftInvalid;
  const message = cause instanceof Error ? cause.message : String(cause);
  if (files && OxitoneError.isOxitoneError(cause) && code === ErrorCode.DraftInvalid) {
    const { path, line, column } = cause.details ?? {};
    if (
      path &&
      files.has(path) &&
      typeof line === "number" &&
      Number.isSafeInteger(line) &&
      line > 0 &&
      typeof column === "number" &&
      Number.isSafeInteger(column) &&
      column > 0
    ) {
      return { code, message, location: { file: path, line, column } };
    }
  }
  return { code, message };
}
