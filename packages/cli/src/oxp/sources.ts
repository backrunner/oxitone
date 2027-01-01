import { isAbsolute } from "node:path";
import {
  normalizeRegistrySource,
  parseOxpPackageSpec,
  type OxpRegistrySource,
  type OxpRegistryAuth,
} from "@oxitone/oxp";
import { ErrorCode, OxitoneError, pluginIdSchema } from "@oxitone/protocol";

export type UpdateMode = "off" | "check" | "apply";
export interface NamedSource {
  name: string;
  registry: string;
  publicKey: string;
  plugins: string[];
  mode: UpdateMode;
  auth?: OxpRegistryAuth;
  productId?: string;
}

/** The default feed is optional. Named sources reserve their plugin IDs even with background checks off. */
export interface UpdateSettings {
  formatVersion: 1;
  registry?: string;
  publicKey?: string;
  mode: UpdateMode;
  allowedVerified?: string[];
  sources?: NamedSource[];
}

export interface RegistryProfile extends OxpRegistrySource {
  name: string;
  mode: UpdateMode;
  allowedVerified?: string[];
  plugins?: string[];
  excluded?: string[];
}

export function invalid(message: string): never {
  throw new OxitoneError(ErrorCode.InvalidProject, message);
}

function knownFields(data: Record<string, unknown>, keys: string[]) {
  if (Object.keys(data).some((key) => !keys.includes(key))) invalid("Unknown OXP settings field");
}
const validMode = (value: unknown) => value === "off" || value === "check" || value === "apply";

function namedSource(row: unknown): NamedSource {
  if (!row || typeof row !== "object") invalid("Invalid named OXP source");
  const data = row as Record<string, unknown>;
  knownFields(data, ["name", "mode", "registry", "publicKey", "plugins", "auth", "productId"]);
  const { name, mode, registry, publicKey, plugins, auth, productId } = data;
  if (typeof name !== "string" || !/^[a-z][a-z0-9_-]{0,47}$/.test(name) || name === "default")
    invalid("Invalid or reserved OXP source name");
  if (
    !validMode(mode) ||
    typeof registry !== "string" ||
    !registry.startsWith("https://") ||
    typeof publicKey !== "string" ||
    !isAbsolute(publicKey)
  )
    invalid("Named sources require HTTPS and an explicit public key");
  if (
    !Array.isArray(plugins) ||
    !plugins.length ||
    plugins.length > 256 ||
    plugins.some((id) => !pluginIdSchema.safeParse(id).success || id.startsWith("oxitone."))
  )
    invalid("Provide explicit, non-reserved plugin IDs for this source");
  if (auth !== undefined && (!auth || typeof auth !== "object")) invalid("Invalid OXP registry auth references");
  if (productId !== undefined && typeof productId !== "string") invalid("Invalid OXP product ID");
  const source = normalizeRegistrySource({
    registry,
    publicKey,
    ...(auth ? { auth: auth as OxpRegistryAuth } : {}),
    ...(productId !== undefined ? { productId } : {}),
  });
  return {
    name,
    mode,
    registry: source.registry,
    publicKey,
    plugins,
    ...(source.auth ? { auth: source.auth as OxpRegistryAuth } : {}),
    ...(productId ? { productId } : {}),
  };
}

export function parseSettings(data: Record<string, unknown>): UpdateSettings {
  knownFields(data, ["formatVersion", "registry", "publicKey", "mode", "allowedVerified", "sources"]);
  const { registry, publicKey, mode, allowedVerified, sources } = data;
  if (data.formatVersion !== 1 || !validMode(mode)) invalid("Invalid OXP update settings");
  const settings: UpdateSettings = { formatVersion: 1, mode };
  if (registry !== undefined) {
    if (
      typeof registry !== "string" ||
      (!isAbsolute(registry) && !registry.startsWith("https://")) ||
      (publicKey !== undefined && (typeof publicKey !== "string" || !isAbsolute(publicKey)))
    )
      invalid("Invalid OXP update settings");
    settings.registry = normalizeRegistrySource({ registry, ...(publicKey ? { publicKey } : {}) }).registry;
    if (publicKey) settings.publicKey = publicKey;
    if (allowedVerified !== undefined) {
      if (
        !Array.isArray(allowedVerified) ||
        allowedVerified.length > 64 ||
        allowedVerified.some((name) => typeof name !== "string" || parseOxpPackageSpec(name + "@1.0.0").name !== name)
      )
        invalid("Invalid trusted npm packages");
      settings.allowedVerified = allowedVerified;
    }
  } else if (mode !== "off" || publicKey !== undefined || allowedVerified !== undefined)
    invalid("Missing default OXP registry");
  if (sources !== undefined) {
    if (!Array.isArray(sources) || sources.length > 16) invalid("Expected up to 16 named OXP sources");
    settings.sources = sources.map(namedSource);
    const ids = settings.sources.flatMap((s) => s.plugins);
    if (new Set(ids).size !== ids.length || new Set(settings.sources.map((s) => s.name)).size !== sources.length)
      invalid("Each OXP source name and private plugin ID must be unique");
  }
  return settings;
}

export function profiles(settings?: UpdateSettings): RegistryProfile[] {
  if (!settings) return [];
  const named = settings.sources ?? [];
  if (!settings.registry) return named;
  return [
    ...named,
    {
      name: "default",
      mode: settings.mode,
      registry: settings.registry,
      ...(settings.publicKey ? { publicKey: settings.publicKey } : {}),
      ...(settings.allowedVerified ? { allowedVerified: settings.allowedVerified } : {}),
      excluded: named.flatMap((s) => s.plugins),
    },
  ];
}

export function includesPlugin(profile: RegistryProfile, id: string) {
  return profile.plugins ? profile.plugins.includes(id) : !profile.excluded?.includes(id);
}

export function findSource(sources: RegistryProfile[], name: string) {
  return sources.find((s) => s.name === name) ?? invalid("Unknown OXP registry source");
}
