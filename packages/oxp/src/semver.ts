import {
  compareSemver,
  ErrorCode,
  isValidVersionRange,
  matchesVersionRange,
  parseSemver,
  type ParsedSemver,
} from "@oxitone/protocol";
import { oxpError } from "./format.js";

export { compareSemver, matchesVersionRange, parseSemver, type ParsedSemver };

/** Validate a SemVer range specification, throwing `InvalidProject` when malformed. */
export function validateVersionRange(range?: string): void {
  if (range === undefined) return;
  if (!isValidVersionRange(range)) {
    throw oxpError(`invalid OXP version range ${JSON.stringify(range)}`, ErrorCode.InvalidProject);
  }
}
