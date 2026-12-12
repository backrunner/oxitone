import { ErrorCode, OxitoneError } from "./errors.js";

/** Current protocol version (`major.minor`). Major bumps are breaking. */
export const PROTOCOL_VERSION = "1.7";

export const PROTOCOL_MAJOR = 1;
export const PROTOCOL_MINOR = 7;

/** Portable on-disk project manifest format version (`major.minor`). */
export const PROJECT_FORMAT_VERSION = "1.0";

export const PROJECT_FORMAT_MAJOR = 1;
export const PROJECT_FORMAT_MINOR = 0;

export type VersionRemediationAction = "upgrade-oxitone" | "migrate-project" | "fix-manifest";

const VERSION_PATTERN = /^(\d+)\.(\d+)$/;

function checkMajorMinorVersion(
  version: string,
  label: "protocolVersion" | "project formatVersion",
  expectedMajor: number,
  expectedMinor: number,
  expectedDisplay: string,
): void {
  const match = VERSION_PATTERN.exec(version);
  if (match === null) {
    throw new OxitoneError(
      ErrorCode.ProtocolVersionUnsupported,
      `malformed ${label}: ${JSON.stringify(version)} (expected ${expectedDisplay})`,
      { details: { found: version, supported: expectedDisplay, action: "fix-manifest" } },
    );
  }
  const major = Number(match[1]);
  const minor = Number(match[2]);
  if (major === expectedMajor && minor <= expectedMinor) return;

  const isNewer = major > expectedMajor || (major === expectedMajor && minor > expectedMinor);
  const action: VersionRemediationAction = isNewer ? "upgrade-oxitone" : "migrate-project";
  const hint = isNewer
    ? "upgrade oxitone (`oxitone upgrade`) to open newer projects"
    : "migrate the project to the current major format";
  throw new OxitoneError(
    ErrorCode.ProtocolVersionUnsupported,
    `unsupported ${label} ${version}; this build supports ${expectedDisplay} (${hint})`,
    { details: { found: version, supported: expectedDisplay, action } },
  );
}

/**
 * Validate a `protocolVersion` string from a wire message. Unknown major
 * versions and minors newer than this implementation are rejected.
 */
export function checkProtocolVersion(version: string): void {
  checkMajorMinorVersion(version, "protocolVersion", PROTOCOL_MAJOR, PROTOCOL_MINOR, PROTOCOL_VERSION);
}

/**
 * Validate a portable `oxitone.project.json` `formatVersion` string (`major.minor`).
 * Unknown major versions and newer minor format versions are rejected with remediation details.
 */
export function checkProjectFormatVersion(version: string): void {
  checkMajorMinorVersion(
    version,
    "project formatVersion",
    PROJECT_FORMAT_MAJOR,
    PROJECT_FORMAT_MINOR,
    PROJECT_FORMAT_VERSION,
  );
}
