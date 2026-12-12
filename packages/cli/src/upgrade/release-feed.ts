import { ErrorCode, OxitoneError, parseSemver } from "@oxitone/protocol";
import type { InstallChannel } from "./provenance.js";

export interface ReleaseAssetInfo {
  readonly name: string;
  readonly url: string;
}

export interface ReleaseDescriptor {
  readonly version: string;
  readonly tag: string;
  readonly source: "github" | "npm";
  readonly archiveName?: string;
  readonly archiveUrl?: string;
  readonly checksumsUrl?: string;
  readonly publishedAt?: string;
}

interface GitHubReleasePayload {
  tag_name?: string;
  prerelease?: boolean;
  published_at?: string;
  assets?: { name?: string; browser_download_url?: string }[];
}

const DEFAULT_GITHUB_API = "https://api.github.com/repos/backrunner/oxitone/releases";
const DEFAULT_NPM_REGISTRY = "https://registry.npmjs.org";

async function fetchJson<T>(url: string, timeoutMs: number): Promise<T> {
  const response = await fetch(url, {
    headers: {
      Accept: "application/json",
      "User-Agent": "oxitone-cli-updater",
    },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok) {
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `release metadata request failed (HTTP ${response.status}) for ${url}`,
      { details: { url, status: response.status } },
    );
  }
  return (await response.json()) as T;
}

async function fetchText(url: string, timeoutMs: number): Promise<string> {
  const response = await fetch(url, {
    headers: { "User-Agent": "oxitone-cli-updater" },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok) {
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `release checksum request failed (HTTP ${response.status}) for ${url}`,
      { details: { url, status: response.status } },
    );
  }
  return await response.text();
}

function normalizeVersionTag(rawTag: string): string {
  const cleaned = rawTag.trim().replace(/^v/, "");
  if (!parseSemver(cleaned)) {
    throw new OxitoneError(ErrorCode.InvalidProject, `release tag carries non-SemVer version: ${rawTag}`);
  }
  return cleaned;
}

export async function fetchNpmRelease(
  targetVersion: string | undefined,
  env: NodeJS.ProcessEnv = process.env,
  timeoutMs = 10_000,
): Promise<ReleaseDescriptor> {
  const base = (env.OXITONE_NPM_REGISTRY_URL?.trim() || DEFAULT_NPM_REGISTRY).replace(/\/+$/, "");
  const selector = targetVersion ? normalizeVersionTag(targetVersion) : "latest";
  const url = `${base}/%40oxitone%2Fcli/${encodeURIComponent(selector)}`;
  const payload = await fetchJson<{ version?: string }>(url, timeoutMs);
  if (typeof payload.version !== "string" || !parseSemver(payload.version)) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `npm registry response missing valid version at ${url}`);
  }
  return {
    version: payload.version,
    tag: `v${payload.version}`,
    source: "npm",
  };
}

export async function fetchGitHubRelease(
  targetVersion: string | undefined,
  arch: string = process.arch,
  env: NodeJS.ProcessEnv = process.env,
  timeoutMs = 10_000,
): Promise<ReleaseDescriptor> {
  const apiBase = (env.OXITONE_RELEASE_API_URL?.trim() || DEFAULT_GITHUB_API).replace(/\/+$/, "");
  const endpoint = targetVersion ? `${apiBase}/tags/v${normalizeVersionTag(targetVersion)}` : `${apiBase}/latest`;
  const payload = await fetchJson<GitHubReleasePayload>(endpoint, timeoutMs);
  if (typeof payload.tag_name !== "string") {
    throw new OxitoneError(ErrorCode.AssetUnavailable, `GitHub release response missing tag_name at ${endpoint}`);
  }
  const version = normalizeVersionTag(payload.tag_name);
  const archiveName = `oxitone-v${version}-darwin-${arch}.tar.gz`;
  const checksumsName = `oxitone-v${version}-checksums.txt`;
  const assets = payload.assets ?? [];
  const archiveAsset = assets.find((asset) => asset.name === archiveName);
  const checksumsAsset = assets.find((asset) => asset.name === checksumsName);
  return {
    version,
    tag: payload.tag_name,
    source: "github",
    archiveName,
    ...(archiveAsset?.browser_download_url ? { archiveUrl: archiveAsset.browser_download_url } : {}),
    ...(checksumsAsset?.browser_download_url ? { checksumsUrl: checksumsAsset.browser_download_url } : {}),
    ...(payload.published_at ? { publishedAt: payload.published_at } : {}),
  };
}

export async function fetchTargetRelease(options: {
  channel: InstallChannel;
  targetVersion?: string;
  arch?: string;
  env?: NodeJS.ProcessEnv;
  timeoutMs?: number;
}): Promise<ReleaseDescriptor> {
  const env = options.env ?? process.env;
  const timeoutMs = options.timeoutMs ?? 10_000;
  if (options.channel === "npm" && !env.OXITONE_RELEASE_API_URL) {
    return fetchNpmRelease(options.targetVersion, env, timeoutMs);
  }
  return fetchGitHubRelease(options.targetVersion, options.arch ?? process.arch, env, timeoutMs);
}

export function parseChecksumManifest(text: string, archiveName: string): string {
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const match = /^([a-fA-F0-9]{64})\s+\*?(.+)$/.exec(line);
    if (!match) continue;
    const [, digest, filename] = match;
    if (filename!.trim() === archiveName) {
      return digest!.toLowerCase();
    }
  }
  throw new OxitoneError(ErrorCode.AssetUnavailable, `checksum manifest does not contain an entry for ${archiveName}`);
}

export async function fetchExpectedArchiveSha256(
  checksumsUrl: string,
  archiveName: string,
  timeoutMs = 10_000,
): Promise<string> {
  const text = await fetchText(checksumsUrl, timeoutMs);
  return parseChecksumManifest(text, archiveName);
}
