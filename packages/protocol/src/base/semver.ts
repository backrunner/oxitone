export interface ParsedSemver {
  readonly major: number;
  readonly minor: number;
  readonly patch: number;
  readonly prerelease: readonly (number | string)[];
}

type ComparatorOp = "^" | "~" | ">=" | ">" | "<=" | "<" | "=";

interface Comparator {
  readonly op: ComparatorOp;
  readonly version: ParsedSemver;
}

const SEMVER_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$/;

export function parseSemver(version: string): ParsedSemver | undefined {
  const match = SEMVER_RE.exec(version.trim());
  if (!match) return undefined;
  const major = Number(match[1]);
  const minor = Number(match[2]);
  const patch = Number(match[3]);
  if (!Number.isSafeInteger(major) || !Number.isSafeInteger(minor) || !Number.isSafeInteger(patch)) {
    return undefined;
  }
  const prerelease = match[4] ? match[4].split(".").map((part) => (/^\d+$/.test(part) ? Number(part) : part)) : [];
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
    .map((token) => token.trim())
    .filter((token) => token.length > 0);
  if (tokens.length === 0) return undefined;

  const comparators: Comparator[] = [];
  for (const token of tokens) {
    if (token === "*") continue;
    const match = /^(>=|<=|>|<|=|\^|~)?(.+)$/.exec(token);
    if (!match) return undefined;
    const op = (match[1] as ComparatorOp | undefined) ?? "=";
    const version = parseSemver(match[2]!);
    if (!version) return undefined;
    comparators.push({ op, version });
  }
  return comparators.length === 0 ? "wildcard" : comparators;
}

function matchesComparator(version: ParsedSemver, comp: Comparator): boolean {
  const base = comp.version;
  const cmp = compareSemver(version, base);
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
      if (base.major > 0) return version.major === base.major;
      if (base.minor > 0) return version.major === 0 && version.minor === base.minor;
      return version.major === 0 && version.minor === 0 && version.patch === base.patch;
    case "~":
      return cmp >= 0 && version.major === base.major && version.minor === base.minor;
  }
}

export function isValidVersionRange(range: string): boolean {
  return range.trim().length > 0 && parseComparators(range) !== undefined;
}

/** SemVer 2.0.0 range matcher supporting exact, `^`, `~`, `>=`, `>`, `<=`, `<`, `=`, compound ranges, and `*`. */
export function matchesVersionRange(version: string, range?: string): boolean {
  const parsedVersion = parseSemver(version);
  if (!parsedVersion) return false;
  const parsed = range === undefined ? "wildcard" : parseComparators(range);
  if (parsed === undefined) return false;
  if (parsed === "wildcard") return parsedVersion.prerelease.length === 0;

  if (parsedVersion.prerelease.length > 0) {
    const allowedByPrereleaseTuple = parsed.some(
      (comp) =>
        comp.version.prerelease.length > 0 &&
        comp.version.major === parsedVersion.major &&
        comp.version.minor === parsedVersion.minor &&
        comp.version.patch === parsedVersion.patch,
    );
    if (!allowedByPrereleaseTuple) return false;
  }
  return parsed.every((comp) => matchesComparator(parsedVersion, comp));
}

export type ToolchainCompatibility =
  | { readonly compatible: true; readonly drift?: "patch" | "minor" }
  | {
      readonly compatible: false;
      readonly action: "upgrade-oxitone" | "upgrade-project";
      readonly reason: string;
    };

/**
 * Compare a host/CLI version against a project-resolved `oxitone` SDK version.
 * Pre-1.0 treats `0.minor` as breaking; 1.0+ requires matching major and `cli.minor >= sdk.minor`.
 */
export function checkToolchainCompatibility(hostVersion: string, sdkVersion: string): ToolchainCompatibility {
  const host = parseSemver(hostVersion);
  const sdk = parseSemver(sdkVersion);
  if (!host || !sdk) {
    return {
      compatible: false,
      action: "upgrade-project",
      reason: `unparseable toolchain versions (host=${hostVersion}, projectSdk=${sdkVersion})`,
    };
  }
  if (host.major === 0 || sdk.major === 0) {
    if (host.major === 0 && sdk.major === 0 && host.minor === sdk.minor) {
      return host.patch === sdk.patch ? { compatible: true } : { compatible: true, drift: "patch" };
    }
    const hostBehind = compareSemver(sdk, host) > 0;
    return {
      compatible: false,
      action: hostBehind ? "upgrade-oxitone" : "upgrade-project",
      reason: hostBehind
        ? `project SDK ${sdkVersion} requires a newer Oxitone CLI/host (current ${hostVersion}); run \`oxitone upgrade\` or invoke the project-local CLI`
        : `project SDK ${sdkVersion} targets an older pre-1.0 minor than Oxitone CLI ${hostVersion}; run \`oxitone project upgrade\``,
    };
  }
  if (sdk.major !== host.major) {
    const hostBehind = sdk.major > host.major;
    return {
      compatible: false,
      action: hostBehind ? "upgrade-oxitone" : "upgrade-project",
      reason: hostBehind
        ? `project SDK ${sdkVersion} requires Oxitone major ${sdk.major}.x (current ${hostVersion}); run \`oxitone upgrade\``
        : `project SDK ${sdkVersion} targets Oxitone major ${sdk.major}.x (current ${hostVersion}); run \`oxitone project upgrade\``,
    };
  }
  if (sdk.minor > host.minor) {
    return {
      compatible: false,
      action: "upgrade-oxitone",
      reason: `project SDK ${sdkVersion} uses newer minor features than Oxitone CLI ${hostVersion}; run \`oxitone upgrade\``,
    };
  }
  if (sdk.minor < host.minor) return { compatible: true, drift: "minor" };
  return host.patch === sdk.patch ? { compatible: true } : { compatible: true, drift: "patch" };
}
