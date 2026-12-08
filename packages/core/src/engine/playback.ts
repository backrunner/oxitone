import {
  ErrorCode,
  OxitoneError,
  type EngineOptions,
  type CompileOptions,
  type MidiExportOptions,
  type MidiExportReport,
  type ProjectSnapshot,
  type RenderOptions,
  type InspectAudioOptions,
  type AudioInspection,
  type RenderReport,
  registerPluginOptionsSchema,
  registerVst3OptionsSchema,
  type RegisterVst3Options,
  type RegisteredVst3,
  type RegisterPluginOptions,
  type RegisteredPlugin,
  type PluginUiManifest,
} from "@oxitone/protocol";
import {
  compile as nativeCompile,
  createEngine,
  dispose as nativeDispose,
  renderAudio as nativeRenderAudio,
  inspectAudio as nativeInspectAudio,
  renderWav as nativeRenderWav,
  exportMidi as nativeExportMidi,
  registerPlugin as nativeRegisterPlugin,
  registerVst3 as nativeRegisterVst3,
} from "@oxitone/native";
import { resolve } from "#platform-path";
import { Session, withTempEngine, type TransportPosition, type LoopRegion } from "./session.js";
import type { BarBeatPosition } from "../timing/time-signature.js";

/** Native session lifecycle, separate from project authoring state. */
export type ProjectCompileOptions = EngineOptions & CompileOptions;

export abstract class ProjectPlayback {
  private activeSession?: Session;
  private pluginList: RegisterPluginOptions[] = [];
  private vst3List: RegisterVst3Options[] = [];
  private pluginUiList: PluginUiManifest[] = [];
  private policy: EngineOptions["allowPlugins"];
  get registeredPlugins(): RegisterPluginOptions[] {
    return structuredClone(this.pluginList);
  }
  get registeredVst3Plugins(): RegisterVst3Options[] {
    return structuredClone(this.vst3List);
  }
  withVst3Registration(input: RegisterVst3Options): this {
    this.registerVst3(input);
    return this;
  }
  /** Register an isolated class for this project's current and future native engines. */
  registerVst3(input: RegisterVst3Options): RegisteredVst3 {
    const plugin = registerVst3OptionsSchema.parse(input);
    plugin.source.bundlePath = resolve(plugin.source.bundlePath);
    plugin.helperPath = resolve(plugin.helperPath);
    const policy = this.policy ?? plugin.source.allowPlugins;
    const engine = createEngine({ allowPlugins: policy });
    try {
      for (const existing of this.pluginList) nativeRegisterPlugin(engine, existing);
      for (const existing of this.vst3List) nativeRegisterVst3(engine, existing);
      const result = nativeRegisterVst3(engine, plugin);
      const pinned = { ...plugin, source: { ...plugin.source, expectedHash: result.sha256 } };
      this.session?.registerVst3(pinned);
      if (
        !this.vst3List.some(
          (existing) =>
            existing.source.classId.toLowerCase() === plugin.source.classId.toLowerCase() &&
            existing.source.expectedHash === result.sha256,
        )
      )
        this.vst3List.push(pinned);
      this.policy = policy;
      return result;
    } finally {
      nativeDispose(engine);
    }
  }
  get pluginPolicy(): EngineOptions["allowPlugins"] {
    return this.policy;
  }
  /** Fluent authoring registration; signature policy and hash checks are identical to registerPlugin. */
  withPluginRegistration(input: RegisterPluginOptions): this {
    this.registerPlugin(input);
    return this;
  }

  /** Register a native Preview panel for an exact built-in or dylib plugin version.
   * Layout validation is local to Preview: invalid layouts never reject valid audio.
   * Static imports are watched; UI metadata does not change the musical revision or saved project.
   */
  registerPluginUi(layout: PluginUiManifest): this {
    const copy = structuredClone(layout);
    const index = this.pluginUiList.findIndex(
      (ui) => ui.pluginId === copy.pluginId && ui.pluginVersion === copy.pluginVersion,
    );
    if (index < 0) this.pluginUiList.push(copy);
    else this.pluginUiList[index] = copy;
    return this;
  }
  get registeredPluginUis(): PluginUiManifest[] {
    return structuredClone(this.pluginUiList);
  }

  /** Register trusted plugin code for this project's current and future engines. */
  registerPlugin(input: RegisterPluginOptions, options: Pick<EngineOptions, "allowPlugins"> = {}): RegisteredPlugin {
    const plugin = registerPluginOptionsSchema.parse(input);
    plugin.libraryPath = resolve(plugin.libraryPath);
    const policy = options.allowPlugins ?? this.policy;
    const engine = createEngine({ allowPlugins: policy });
    try {
      for (const existing of this.pluginList) nativeRegisterPlugin(engine, existing);
      for (const existing of this.vst3List) nativeRegisterVst3(engine, existing);
      const result = nativeRegisterPlugin(engine, plugin);
      this.session?.registerPlugin({ ...plugin, expectedHash: result.sha256 });
      if (
        !this.pluginList.some(
          (entry) =>
            entry.manifest.pluginId === result.pluginId && entry.manifest.pluginVersion === result.pluginVersion,
        )
      ) {
        this.pluginList.push({ ...plugin, expectedHash: result.sha256 });
      }
      this.policy = policy;
      return result;
    } finally {
      nativeDispose(engine);
    }
  }
  protected projectAssetBaseDir: string | undefined;
  /** Absolute resource directory retained when restoring a portable project. */
  get assetBaseDir(): string | undefined {
    return this.projectAssetBaseDir;
  }

  abstract snapshot(): ProjectSnapshot;
  abstract barBeatToBeats(position: BarBeatPosition): number;

  /**
   * Create a native engine and compile the current snapshot; the returned
   * session holds the `engineId` for transport, `setParameter`, offline
   * render and MIDI export. Replaces (and disposes) any previous session.
   */
  async compile(options?: ProjectCompileOptions): Promise<Session> {
    options = { assetBaseDir: this.assetBaseDir, allowPlugins: this.policy, ...options };
    const engine = createEngine(options);
    let snapshot: ProjectSnapshot;
    try {
      for (const plugin of this.pluginList) nativeRegisterPlugin(engine, plugin);
      for (const plugin of this.vst3List) nativeRegisterVst3(engine, plugin);
      snapshot = nativeCompile(engine, this.snapshot(), { assetBaseDir: options?.assetBaseDir });
    } catch (error) {
      nativeDispose(engine);
      throw error;
    }
    const previous = this.activeSession;
    this.activeSession = new Session(engine, () => this.snapshot(), snapshot, { assetBaseDir: options?.assetBaseDir });
    if (previous !== undefined) {
      await previous.dispose();
    }
    return this.activeSession;
  }

  /** The session from the last `compile()`/`play()`, if still active. */
  get session(): Session | undefined {
    return this.activeSession?.disposed ? undefined : this.activeSession;
  }

  private requireSession(): Session {
    const session = this.session;
    if (session === undefined) {
      throw new OxitoneError(ErrorCode.InvalidProject, "no active session; call compile() or play() first");
    }
    return session;
  }

  /** One-shot offline WAV export on a temporary engine (04 §RenderOptions). */
  async renderWav(options: RenderOptions): Promise<RenderReport> {
    const snapshot = this.snapshot();
    return withTempEngine(
      (engine) => nativeRenderWav(engine, snapshot, { assetBaseDir: this.assetBaseDir, ...options }),
      { allowPlugins: this.policy },
      this.pluginList,
      this.vst3List,
    );
  }

  /** One-shot offline multi-format audio export on a temporary engine (`wav`, `flac`, `mp3`, `ogg`, `m4a`, `aac`). */
  async renderAudio(options: RenderOptions): Promise<RenderReport> {
    const snapshot = this.snapshot();
    return withTempEngine(
      (engine) => nativeRenderAudio(engine, snapshot, { assetBaseDir: this.assetBaseDir, ...options }),
      { allowPlugins: this.policy },
      this.pluginList,
      this.vst3List,
    );
  }

  /** Capture offline audio and events with the project's registered plugins and assets. */
  async inspectAudio(options: InspectAudioOptions): Promise<AudioInspection> {
    const snapshot = this.snapshot();
    return withTempEngine(
      (engine) => nativeInspectAudio(engine, snapshot, { assetBaseDir: this.assetBaseDir, ...options }),
      { allowPlugins: this.policy },
      this.pluginList,
      this.vst3List,
    );
  }

  /** One-shot SMF Type 1 export on a temporary engine. */
  async exportMidi(options: MidiExportOptions): Promise<MidiExportReport> {
    const snapshot = this.snapshot();
    return withTempEngine((engine) => nativeExportMidi(engine, snapshot, options));
  }

  /** Compile/update the authored revision and start playback; returns the active session. */
  async play(position?: TransportPosition, loop?: LoopRegion): Promise<Session> {
    const session = this.session ?? (await this.compile());
    if (session.revision !== BigInt(this.snapshot().revision)) await session.update();
    await session.play(position, loop);
    return session;
  }

  async pause(): Promise<void> {
    await this.requireSession().pause();
  }

  async stop(): Promise<void> {
    await this.requireSession().stop();
  }

  async seek(position: TransportPosition): Promise<void> {
    await this.requireSession().seek(position);
  }
}
