import { z } from "zod";
import { compareSemver, parseSemver } from "../base/semver.js";

export const pluginVersionSchema = z
  .string()
  .min(5)
  .max(128)
  .regex(
    /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*)?(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$/,
    "must be a valid SemVer 2.0.0 version string",
  )
  .refine((value) => parseSemver(value) !== undefined, "version components must be safe integers");

export const pluginHostFields = {
  minHostVersion: pluginVersionSchema,
  maxHostVersionExclusive: pluginVersionSchema.optional(),
};

export interface PluginHostRequirement {
  minHostVersion: string;
  maxHostVersionExclusive?: string | undefined;
}

export function validHostInterval(requirement: PluginHostRequirement): boolean {
  const min = parseSemver(requirement.minHostVersion);
  const max = requirement.maxHostVersionExclusive;
  if (!min || max === undefined) return !!min;
  const upper = parseSemver(max);
  return !!upper && compareSemver(min, upper) < 0;
}

/** ABI compatibility and host release compatibility are independent. Build metadata has no precedence. */
export function supportsPluginHost(requirement: PluginHostRequirement, hostVersion: string): boolean {
  const host = parseSemver(hostVersion);
  const min = parseSemver(requirement.minHostVersion);
  if (!host || !min || compareSemver(host, min) < 0) return false;
  if (requirement.maxHostVersionExclusive === undefined) return true;
  const max = parseSemver(requirement.maxHostVersionExclusive);
  return !!max && compareSemver(host, max) < 0;
}

export function pluginHostRange(requirement: PluginHostRequirement): string {
  const max = requirement.maxHostVersionExclusive;
  return `>=${requirement.minHostVersion}${max ? ` <${max}` : ""}`;
}
