import { ErrorCode } from "@oxitone/protocol";
import { oxpError } from "./format.js";

export interface ParsedSemver {
  major: number;
  minor: number;
  patch: number;
  prerelease: (number | string)[];
}

type ComparatorOp = "^" | "~" | ">=" | ">" | "<=" | "<" | "=";

interface Comparator {
  op: ComparatorOp;
  version: ParsedSemver;
}

const SEMVER_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$/;

export function parseSemver(version: string): ParsedSemver | undefined {
  const m = SEMVER_RE.exec(version.trim());
  if (!m) return undefined;
  const major = Number(m[1]);
  const minor = Number(m[2]);
  const patch = Number(m[3]);
  if (!Number.isSafeInteger(major) || !Number.isSafeInteger(minor) || !Number.isSafeInteger(patch)) {
    return undefined;
  }
  const prerelease = m[4] ? m[4].split(".").map((part) => (/^\d+$/.test(part) ? Number(part) : part)) : [];
  return { major, minor, patch, prerelease };
}

/** Standard SemVer 2.0.0 precedence comparison (release > prerelease). */
export function compareSemver(a: ParsedSemver, b: ParsedSemver): number {
  if (a.major !== b.major) return a.major - b.major;
  if (a.minor !== b.minor) return a.minor - b.minor;
  if (a.patch !== b.patch) return a.patch - b.patch;
  if (a.prerelease.length === 0 && b.prerelease.length === 0) return 0;
  if (a.prerelease.length === 0) return 1;
  if (b.prerelease.length === 0) return -1;
  const len = Math.min(a.prerelease.length, b.prerelease.length);
  for (let i = 0; i < len; i++) {
    const ai = a.prerelease[i]!;
    const bi = b.prerelease[i]!;
    if (ai === bi) continue;
    if (typeof ai === "number" && typeof bi === "number") return ai - bi;
    if (typeof ai === "number") return -1;
    if (typeof bi === "number") return 1;
    return ai < bi ? -1 : 1;
  }
  return a.prerelease.length - b.prerelease.length;
}

function parseComparators(range: string): Comparator[] | "wildcard" | undefined {
  const trimmed = range.trim();
  if (trimmed === "" || trimmed === "*" || trimmed === "latest") return "wildcard";
  const normalized = trimmed.replace(/(>=|<=|>|<|=|\^|~)\s+/g, "$1");
  const tokens = normalized
    .split(/[\s,]+/)
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
  if (tokens.length === 0) return undefined;

  const comparators: Comparator[] = [];
  for (const token of tokens) {
    if (token === "*") continue;
    const m = /^(>=|<=|>|<|=|\^|~)?(.+)$/.exec(token);
    if (!m) return undefined;
    const op = (m[1] as ComparatorOp | undefined) ?? "=";
    const version = parseSemver(m[2]!);
    if (!version) return undefined;
    comparators.push({ op, version });
  }
  return comparators.length === 0 ? "wildcard" : comparators;
}

function matchesComparator(v: ParsedSemver, comp: Comparator): boolean {
  const base = comp.version;
  const cmp = compareSemver(v, base);
  switch (comp.op) {
    case "=":
      return cmp === 0;
    case ">=":
      return cmp >= 0;
    case ">":
      return cmp > 0;
    case "<=":
      return cmp <= 0;
    case "<":
      return cmp < 0;
    case "^":
      if (cmp < 0) return false;
      if (base.major > 0) return v.major === base.major;
      if (base.minor > 0) return v.major === 0 && v.minor === base.minor;
      return v.major === 0 && v.minor === 0 && v.patch === base.patch;
    case "~":
      return cmp >= 0 && v.major === base.major && v.minor === base.minor;
  }
}

/** Validate a SemVer range specification, throwing `InvalidProject` when malformed. */
export function validateVersionRange(range?: string): void {
  if (range === undefined) return;
  if (parseComparators(range) === undefined) {
    throw oxpError(`invalid OXP version range ${JSON.stringify(range)}`, ErrorCode.InvalidProject);
  }
}

/** SemVer 2.0.0 range matcher supporting exact, `^`, `~`, `>=`, `>`, `<=`, `<`, `=`, compound ranges, and `*`. */
export function matchesVersionRange(version: string, range?: string): boolean {
  const v = parseSemver(version);
  if (!v) return false;
  const parsed = range === undefined ? "wildcard" : parseComparators(range);
  if (parsed === undefined) return false;
  if (parsed === "wildcard") return v.prerelease.length === 0;

  if (v.prerelease.length > 0) {
    const allowedByPrereleaseTuple = parsed.some(
      (c) =>
        c.version.prerelease.length > 0 &&
        c.version.major === v.major &&
        c.version.minor === v.minor &&
        c.version.patch === v.patch,
    );
    if (!allowedByPrereleaseTuple) return false;
  }
  return parsed.every((comp) => matchesComparator(v, comp));
}
