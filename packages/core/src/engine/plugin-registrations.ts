import {
  ErrorCode,
  OxitoneError,
  registerOxpOptionsSchema,
  registerPluginOptionsSchema,
  registerVst3OptionsSchema,
  type EngineOptions,
  type PluginUiManifest,
  type RegisterOxpOptions,
  type RegisterPluginOptions,
  type RegisterVst3Options,
  type RegisteredOxp,
  type RegisteredPlugin,
  type RegisteredVst3,
} from "@oxitone/protocol";
import {
  createEngine,
  dispose as nativeDispose,
  registerOxp as nativeRegisterOxp,
  registerPlugin as nativeRegisterPlugin,
  registerVst3 as nativeRegisterVst3,
  type EngineHandle,
} from "@oxitone/native";
import { resolve } from "#platform-path";
import type { Session } from "./session.js";

/** Manages project-scoped native, OXP, VST3, and UI plugin registrations and trust policy. */
export class ProjectPluginState {
  readonly plugins: RegisterPluginOptions[] = [];
  readonly oxp: RegisterOxpOptions[] = [];
  private readonly oxpIdentities = new Map<string, { oxpSha256: string; binarySha256: string }>();
  readonly vst3: RegisterVst3Options[] = [];
  readonly uis: PluginUiManifest[] = [];
  policy: EngineOptions["allowPlugins"];
  loadBuiltins: EngineOptions["loadBuiltins"];

  engineOptions(overrides: EngineOptions = {}): EngineOptions {
    return {
      allowPlugins: this.policy,
      ...(this.loadBuiltins === undefined ? {} : { loadBuiltins: this.loadBuiltins }),
      ...overrides,
    };
  }

  createConfiguredEngine(overrides: EngineOptions = {}): EngineHandle {
    const engine = createEngine(this.engineOptions(overrides));
    try {
      for (const existing of this.plugins) nativeRegisterPlugin(engine, existing);
      for (const existing of this.oxp) nativeRegisterOxp(engine, existing);
      for (const existing of this.vst3) nativeRegisterVst3(engine, existing);
      return engine;
    } catch (error) {
      nativeDispose(engine);
      throw error;
    }
  }

  registerOxp(
    input: RegisterOxpOptions,
    options: Pick<EngineOptions, "allowPlugins" | "loadBuiltins"> = {},
    session?: Session,
  ): RegisteredOxp {
    const oxp = registerOxpOptionsSchema.parse(input);
    oxp.path = resolve(oxp.path);
    const policy = options.allowPlugins ?? this.policy;
    const loadBuiltins = options.loadBuiltins ?? this.loadBuiltins;
    const engine = this.createConfiguredEngine({
      allowPlugins: policy,
      ...(loadBuiltins === undefined ? {} : { loadBuiltins }),
    });
    try {
      const result = nativeRegisterOxp(engine, oxp);
      const pinned: RegisterOxpOptions = {
        ...oxp,
        expectedOxpHash: result.oxpSha256,
        expectedBinaryHash: result.binarySha256,
      };
      session?.registerOxp(pinned);
      const identityKey = `${result.pluginId}@${result.pluginVersion}`;
      const existingIdentity = this.oxpIdentities.get(identityKey);
      if (!existingIdentity) {
        this.oxpIdentities.set(identityKey, { oxpSha256: result.oxpSha256, binarySha256: result.binarySha256 });
        this.oxp.push(pinned);
      } else if (
        existingIdentity.oxpSha256 !== result.oxpSha256 ||
        existingIdentity.binarySha256 !== result.binarySha256
      ) {
        throw new OxitoneError(
          ErrorCode.PluginManifestMismatch,
          `OXP plugin ${identityKey} is already registered with a different hash`,
        );
      }
      this.policy = policy;
      if (loadBuiltins !== undefined) this.loadBuiltins = loadBuiltins;
      return result;
    } finally {
      nativeDispose(engine);
    }
  }

  registerVst3(input: RegisterVst3Options, session?: Session): RegisteredVst3 {
    const plugin = registerVst3OptionsSchema.parse(input);
    plugin.source.bundlePath = resolve(plugin.source.bundlePath);
    plugin.helperPath = resolve(plugin.helperPath);
    const policy = this.policy ?? plugin.source.allowPlugins;
    const engine = this.createConfiguredEngine({ allowPlugins: policy });
    try {
      const result = nativeRegisterVst3(engine, plugin);
      const pinned = { ...plugin, source: { ...plugin.source, expectedHash: result.sha256 } };
      session?.registerVst3(pinned);
      if (
        !this.vst3.some(
          (existing) =>
            existing.source.classId.toLowerCase() === plugin.source.classId.toLowerCase() &&
            existing.source.expectedHash === result.sha256,
        )
      ) {
        this.vst3.push(pinned);
      }
      this.policy = policy;
      return result;
    } finally {
      nativeDispose(engine);
    }
  }

  registerPlugin(
    input: RegisterPluginOptions,
    options: Pick<EngineOptions, "allowPlugins"> = {},
    session?: Session,
  ): RegisteredPlugin {
    const plugin = registerPluginOptionsSchema.parse(input);
    plugin.libraryPath = resolve(plugin.libraryPath);
    const policy = options.allowPlugins ?? this.policy;
    const engine = this.createConfiguredEngine({ allowPlugins: policy });
    try {
      const result = nativeRegisterPlugin(engine, plugin);
      session?.registerPlugin({ ...plugin, expectedHash: result.sha256 });
      if (
        !this.plugins.some(
          (entry) =>
            entry.manifest.pluginId === result.pluginId && entry.manifest.pluginVersion === result.pluginVersion,
        )
      ) {
        this.plugins.push({ ...plugin, expectedHash: result.sha256 });
      }
      this.policy = policy;
      return result;
    } finally {
      nativeDispose(engine);
    }
  }

  registerUi(layout: PluginUiManifest): void {
    const copy = structuredClone(layout);
    const index = this.uis.findIndex((ui) => ui.pluginId === copy.pluginId && ui.pluginVersion === copy.pluginVersion);
    if (index < 0) this.uis.push(copy);
    else this.uis[index] = copy;
  }
}
