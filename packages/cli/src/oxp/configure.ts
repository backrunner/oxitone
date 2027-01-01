import { resolve } from "node:path";
import { normalizeRegistrySource, parseOxpPackageSpec, readOxpRegistry } from "@oxitone/oxp";
import { readSettings, settingsPath, writeJson } from "./settings.js";
import { findSource, invalid, parseSettings, profiles, type UpdateMode, type UpdateSettings } from "./sources.js";

interface Options {
  source?: string;
  registry?: string;
  "public-key"?: string;
  mode?: UpdateMode;
  plugins?: string;
  "product-id"?: string;
  "token-env"?: string;
  "license-id-env"?: string;
  "remove-source"?: string;
  "allow-verified"?: string;
  "remove-verified"?: string;
}

async function configureDefault(previous: UpdateSettings, opts: Options) {
  if (opts.plugins || opts["product-id"] || opts["token-env"] || opts["license-id-env"])
    invalid("Use --source and --plugins to bind a private registry");
  const registry = opts.registry ?? previous.registry;
  if (!registry) invalid("Provide --registry before setting an update mode");
  const publicKey = opts.registry ? opts["public-key"] : previous.publicKey;
  const source = normalizeRegistrySource({ registry, ...(publicKey ? { publicKey } : {}) });
  const mode = opts.mode ?? (opts.registry ? "check" : previous.mode);
  const allowed = new Set(
    source.registry === previous.registry && source.publicKey === previous.publicKey ? previous.allowedVerified : [],
  );
  const grant = opts["allow-verified"],
    remove = opts["remove-verified"];
  if (grant && remove) invalid("Choose one consent change");
  const index = mode !== "off" || grant ? await readOxpRegistry(source) : undefined;
  if (grant || remove) {
    const name = grant ?? remove!;
    const { pluginId } = parseOxpPackageSpec(name + "@1.0.0");
    if (grant) {
      if (
        !index?.catalog?.publishers.some(
          (p) => p.pluginId === pluginId && !p.blocked && p.tier === "verified" && p.autoUpdate,
        )
      )
        invalid("The registry has not approved automatic updates for this publisher");
      allowed.add(name);
    } else allowed.delete(name);
  }
  return parseSettings({
    formatVersion: 1,
    mode,
    ...source,
    ...(allowed.size ? { allowedVerified: [...allowed].sort() } : {}),
    ...(previous.sources ? { sources: previous.sources } : {}),
  });
}

async function configureNamed(previous: UpdateSettings, opts: Options) {
  if (opts["allow-verified"] || opts["remove-verified"])
    invalid("Verified npm consent applies to the default registry");
  const name = opts.source!;
  if (name === "default") invalid("Configure the default registry without --source");
  const old = previous.sources?.find((s) => s.name === name);
  const tokenEnv = opts["token-env"],
    licenseIdEnv = opts["license-id-env"];
  if (!opts.registry && (!old || opts.plugins || tokenEnv || licenseIdEnv || opts["product-id"]))
    invalid("Reconfigure this source with its URL, key, plugin IDs and credential references together");
  if (opts.registry && (!opts["public-key"] || !opts.plugins))
    invalid("Named sources require --public-key and --plugins");
  // Never inherit credential references when changing endpoints.
  const next = opts.registry
    ? {
        name,
        registry: opts.registry,
        publicKey: resolve(opts["public-key"]!),
        plugins: opts.plugins!.split(",").map((id) => id.trim()),
        mode: opts.mode ?? "check",
        ...(tokenEnv || licenseIdEnv
          ? { auth: { ...(tokenEnv ? { tokenEnv } : {}), ...(licenseIdEnv ? { licenseIdEnv } : {}) } }
          : {}),
        ...(opts["product-id"] ? { productId: opts["product-id"] } : {}),
      }
    : { ...old, mode: opts.mode ?? old!.mode };
  const updated = parseSettings({
    ...previous,
    sources: [...(previous.sources ?? []).filter((s) => s.name !== name), next],
  });
  const selected = findSource(profiles(updated), name);
  if (selected.mode !== "off") {
    const index = await readOxpRegistry(selected);
    if (index.access && !selected.productId)
      updated.sources!.find((s) => s.name === name)!.productId = index.access.productId;
  }
  return updated;
}

export async function configure(args: string[], usage: () => never) {
  const flags = [
    "source",
    "mode",
    "plugins",
    "registry",
    "public-key",
    "token-env",
    "license-id-env",
    "product-id",
    "allow-verified",
    "remove-verified",
    "remove-source",
  ];
  const options: Record<string, string> = {};
  for (let i = 0; i < args.length; i += 2) {
    const flag = args[i]!,
      value = args[i + 1];
    const key = flag.slice(2);
    if (!flag.startsWith("--") || !flags.includes(key) || options[key] || !value || value.startsWith("-")) usage();
    options[key] = value;
  }
  const opts: Options = options;
  if ((opts["public-key"] && !opts.registry) || (opts.mode && !["off", "check", "apply"].includes(opts.mode))) usage();
  const previous = (await readSettings()) ?? { formatVersion: 1, mode: "off" };
  if (!args.length || (opts.source && args.length === 2)) {
    console.log(JSON.stringify(opts.source ? findSource(profiles(previous), opts.source) : previous));
    return;
  }
  let settings: UpdateSettings;
  if (opts["remove-source"]) {
    if (args.length !== 2 || opts["remove-source"] === "default") usage();
    findSource(profiles(previous), opts["remove-source"]);
    settings = { ...previous, sources: previous.sources!.filter((s) => s.name !== opts["remove-source"]) };
  } else settings = opts.source ? await configureNamed(previous, opts) : await configureDefault(previous, opts);
  if (Buffer.byteLength(JSON.stringify(settings)) >= 128 * 1024) invalid("OXP settings are too large");
  await writeJson(settingsPath(), settings);
  console.log(JSON.stringify(settings));
}
