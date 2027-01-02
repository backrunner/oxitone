import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  checkToolchainCompatibility,
  ErrorCode,
  OxitoneError,
  PROTOCOL_MAJOR,
  PROTOCOL_MINOR,
  PROTOCOL_VERSION,
} from "@oxitone/protocol";
import type * as generated from "@oxitone/native-generated";

export interface NativeBinding {
  resolveBeatDuration: typeof generated.resolveBeatDuration;
  resolveTempoSpan: typeof generated.resolveTempoSpan;
  inspectSample: typeof generated.inspectSample;
  cacheSample: typeof generated.cacheSample;
  encodeOggVorbis: typeof generated.encodeOggVorbis;
  createEngine: typeof generated.createEngine;
  compile: typeof generated.compile;
  registerPlugin: typeof generated.registerPlugin;
  registerOxp: typeof generated.registerOxp;
  inspectOxp: typeof generated.inspectOxp;
  importProject: typeof generated.importProject;
  listImportFormats: typeof generated.listImportFormats;
  registerVst3: typeof generated.registerVst3;
  getVst3Instances: typeof generated.getVst3Instances;
  controlVst3Instance: typeof generated.controlVst3Instance;
  getPluginDiagnostics: typeof generated.getPluginDiagnostics;
  getPluginInfo: typeof generated.getPluginInfo;
  dispose: typeof generated.dispose;
  enqueueTransport: typeof generated.enqueueTransport;
  exportMidi: typeof generated.exportMidi;
  getDiagnostics: typeof generated.getDiagnostics;
  getOutputLatency: typeof generated.getOutputLatency;
  getProtocolVersion: typeof generated.getProtocolVersion;
  getEngineVersion?: () => string;
  listOutputDevices: typeof generated.listOutputDevices;
  renderWav: typeof generated.renderWav;
  inspectAudio: typeof generated.inspectAudio;
  renderAudio: typeof generated.renderAudio;
  setParameter: typeof generated.setParameter;
}

export interface NativeAddonInfo {
  readonly path: string;
  readonly protocolVersion: string;
  readonly engineVersion?: string;
}

const require = createRequire(import.meta.url);
const repoRoot = fileURLToPath(new URL("../../..", import.meta.url));
const nativePackageVersion =
  (JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")) as { version?: string }).version ??
  "0.0.0";
const binaryStem = `oxitone-native.${process.platform}-${process.arch}`;
let loadedAddonInfo: NativeAddonInfo | undefined;

function siblingBinary(resolveTarget: string): string | undefined {
  try {
    const packageJson = require.resolve(resolveTarget);
    const candidate = join(dirname(packageJson), `${binaryStem}.node`);
    return existsSync(candidate) ? candidate : undefined;
  } catch {
    return undefined;
  }
}

function nativeGeneratedBinary(): string | undefined {
  return siblingBinary("@oxitone/native-generated/package.json");
}

function platformPackageBinary(): string | undefined {
  // Optional platform packages use the reserved
  // `@oxitone/native-<platform>-<arch>` name; local build outputs remain a
  // development fallback until those packages are published.
  return siblingBinary(`@oxitone/native-${process.platform}-${process.arch}/package.json`);
}

function devBuildBinaries(): string[] {
  return [
    join(repoRoot, "crates", "napi", `${binaryStem}.node`),
    join(repoRoot, "target", "release", "liboxitone_napi.dylib"),
    join(repoRoot, "target", "debug", "liboxitone_napi.dylib"),
  ];
}

function loadAddon(path: string): NativeBinding {
  if (path.endsWith(".node")) {
    return require(path) as NativeBinding;
  }
  const addon = { exports: {} as Record<string, unknown> };
  process.dlopen(addon, path);
  return addon.exports as unknown as NativeBinding;
}

export function verifyAddonCompatibility(
  binding: Pick<NativeBinding, "getProtocolVersion" | "getEngineVersion">,
  addonPath: string,
  jsVersion = nativePackageVersion,
): NativeAddonInfo {
  if (typeof binding.getProtocolVersion !== "function") {
    throw new OxitoneError(
      ErrorCode.ProtocolVersionUnsupported,
      `native addon at ${addonPath} does not export getProtocolVersion`,
      { details: { path: addonPath, expectedProtocolVersion: PROTOCOL_VERSION, action: "upgrade-oxitone" } },
    );
  }
  const addonProtocol = binding.getProtocolVersion();
  const match = /^(\d+)\.(\d+)$/.exec(addonProtocol);
  const major = match ? Number(match[1]) : Number.NaN;
  const minor = match ? Number(match[2]) : Number.NaN;
  if (!match || major !== PROTOCOL_MAJOR || minor !== PROTOCOL_MINOR) {
    throw new OxitoneError(
      ErrorCode.ProtocolVersionUnsupported,
      `native addon at ${addonPath} speaks protocol ${addonProtocol}, expected ${PROTOCOL_VERSION}; align @oxitone/native and native binary versions`,
      {
        details: {
          path: addonPath,
          found: addonProtocol,
          supported: PROTOCOL_VERSION,
          action: "upgrade-oxitone",
        },
      },
    );
  }
  const engineVersion = typeof binding.getEngineVersion === "function" ? binding.getEngineVersion() : undefined;
  if (engineVersion !== undefined) {
    const forward = checkToolchainCompatibility(jsVersion, engineVersion);
    const reverse = checkToolchainCompatibility(engineVersion, jsVersion);
    if (!forward.compatible || !reverse.compatible) {
      throw new OxitoneError(
        ErrorCode.ProtocolVersionUnsupported,
        `native addon version ${engineVersion} at ${addonPath} does not match @oxitone/native ${jsVersion}; reinstall or run \`oxitone upgrade\``,
        {
          details: {
            path: addonPath,
            addonVersion: engineVersion,
            jsVersion,
            action: "upgrade-oxitone",
          },
        },
      );
    }
  }
  return {
    path: addonPath,
    protocolVersion: addonProtocol,
    ...(engineVersion ? { engineVersion } : {}),
  };
}

function nativePathOverride(): string | undefined {
  if (process.versions.deno) {
    const { Deno } = globalThis as unknown as {
      Deno: { permissions: { querySync(query: { name: "env"; variable: string }): { state: string } } };
    };
    // The packaged addon needs no environment grant. Avoid prompting for an optional override.
    if (Deno.permissions.querySync({ name: "env", variable: "OXITONE_NATIVE_PATH" }).state !== "granted") return;
  }
  return process.env.OXITONE_NATIVE_PATH;
}

export function loadNativeBinding(): NativeBinding {
  const explicitOverride = nativePathOverride();
  const candidates = [explicitOverride, nativeGeneratedBinary(), platformPackageBinary(), ...devBuildBinaries()];
  const attempted: string[] = [];
  let loadFailure: Error | undefined;
  let versionFailure: OxitoneError | undefined;
  for (const candidate of candidates) {
    if (candidate === undefined) {
      continue;
    }
    attempted.push(candidate);
    if (!existsSync(candidate)) {
      continue;
    }
    try {
      const binding = loadAddon(candidate);
      loadedAddonInfo = verifyAddonCompatibility(binding, candidate);
      return binding;
    } catch (cause) {
      if (OxitoneError.isOxitoneError(cause)) {
        if (candidate === explicitOverride) throw cause;
        versionFailure ??= cause;
      } else if (cause instanceof Error) {
        loadFailure ??= cause;
      }
    }
  }
  if (versionFailure) throw versionFailure;
  throw new OxitoneError(
    ErrorCode.AssetUnavailable,
    loadFailure
      ? `Cannot load the Oxitone native binding: ${loadFailure.message}`
      : `oxitone native binding not found; run \`pnpm build:native\` first (searched: ${attempted.join(", ") || "<none>"})`,
    { cause: loadFailure },
  );
}

export function getNativeAddonInfo(): NativeAddonInfo {
  if (!loadedAddonInfo) loadNativeBinding();
  return loadedAddonInfo!;
}
