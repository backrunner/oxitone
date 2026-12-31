import { createPublicKey, verify } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { lstat } from "node:fs/promises";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { pipeline } from "node:stream/promises";
import { ErrorCode, OxitoneError, type OxpRegistry } from "@oxitone/protocol";
import { decodeUtf8Strict, oxpError } from "./format.js";
import { parseOxpRegistry } from "./registry.js";

/** Local registry files must be explicitly trusted. HTTPS requires an out-of-band Ed25519 PEM public key. */
export interface OxpRegistrySource {
  registry: string;
  publicKey?: string;
}

export const MAX_REGISTRY_BYTES = 4 * 1024 * 1024;
const MAX_ARCHIVE_BYTES = 512 * 1024 * 1024;

export function normalizeRegistrySource(source: OxpRegistrySource): OxpRegistrySource {
  let registry = source.registry;
  if (!registry.trim()) throw oxpError("Missing OXP registry", ErrorCode.InvalidProject);
  if (!isAbsolute(registry) && /^[a-z][a-z0-9+.-]*:/i.test(registry)) {
    const url = URL.parse(registry);
    if (
      !url ||
      url.protocol !== "https:" ||
      url.username ||
      url.password ||
      url.search ||
      url.hash ||
      url.pathname.endsWith("/")
    )
      throw oxpError(
        "Expected a local registry file or an HTTPS index without credentials, query or fragment",
        ErrorCode.InvalidProject,
      );
    if (!source.publicKey) throw oxpError("HTTPS OXP registries require --public-key");
    registry = url.href;
  } else {
    registry = resolve(registry);
  }
  return { registry, ...(source.publicKey ? { publicKey: resolve(source.publicKey) } : {}) };
}

async function* contents(location: string, limit: number, signal: AbortSignal) {
  let stream: AsyncIterable<Uint8Array>;
  if (isAbsolute(location)) {
    const stat = await lstat(location);
    if (!stat.isFile() || stat.size > limit) throw oxpError("Invalid or oversized local registry file");
    stream = createReadStream(location, { signal });
  } else {
    const response = await fetch(location, { signal, redirect: "error" });
    if (response.status !== 200 || !response.body || Number(response.headers.get("content-length")) > limit) {
      await response.body?.cancel();
      throw oxpError(
        `OXP registry request rejected (HTTP ${response.status} or oversized response)`,
        ErrorCode.AssetUnavailable,
      );
    }
    stream = response.body;
  }
  let bytes = 0;
  for await (const chunk of stream) {
    bytes += chunk.byteLength;
    if (bytes > limit) throw oxpError("OXP registry transfer exceeds size limit", ErrorCode.BudgetExceeded);
    yield chunk;
  }
}

export async function collect(location: string, limit: number, signal: AbortSignal): Promise<Buffer> {
  const chunks: Uint8Array[] = [];
  for await (const chunk of contents(location, limit, signal)) chunks.push(chunk);
  return Buffer.concat(chunks);
}

/** Verify the detached signature over the exact index bytes before parsing any release data. */
export async function readOxpRegistry(input: OxpRegistrySource): Promise<OxpRegistry> {
  try {
    return await loadRegistry(normalizeRegistrySource(input));
  } catch (error) {
    if (OxitoneError.isOxitoneError(error)) throw error;
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `Could not read OXP registry: ${error instanceof Error ? error.message : String(error)}`,
      { cause: error },
    );
  }
}

async function loadRegistry(source: OxpRegistrySource) {
  const signal = AbortSignal.timeout(15_000);
  const bytes = await collect(source.registry, MAX_REGISTRY_BYTES, signal);
  if (source.publicKey) {
    const pem = (await collect(source.publicKey, 16384, signal)).toString("ascii").trim();
    if (!pem.startsWith("-----BEGIN PUBLIC KEY-----") || !pem.endsWith("-----END PUBLIC KEY-----"))
      throw oxpError("Expected a PEM public key for the OXP registry");
    const key = createPublicKey(pem);
    const signature = await collect(source.registry + ".sig", 64, signal);
    if (key.asymmetricKeyType !== "ed25519" || !verify(null, bytes, key, signature))
      throw oxpError("Invalid OXP registry signature");
  }
  let data: unknown;
  try {
    data = JSON.parse(decodeUtf8Strict(bytes, "OXP registry"));
  } catch {
    throw oxpError("Invalid OXP registry JSON");
  }
  return parseOxpRegistry(data);
}

export async function downloadRelease(source: OxpRegistrySource, file: string, staging: string) {
  const { registry } = normalizeRegistrySource(source);
  const location = isAbsolute(registry) ? join(dirname(registry), file) : new URL(file, registry).href;
  const signal = AbortSignal.timeout(90_000);
  await pipeline(
    contents(location, MAX_ARCHIVE_BYTES, signal),
    createWriteStream(staging, { flags: "wx", mode: 0o600 }),
    { signal },
  );
}
