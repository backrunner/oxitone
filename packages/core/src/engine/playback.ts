import {
  ErrorCode,
  OxitoneError,
  type AudioInspection,
  type CompileOptions,
  type EngineOptions,
  type InspectAudioOptions,
  type MidiExportOptions,
  type MidiExportReport,
  type PluginUiManifest,
  type ProjectSnapshot,
  type RegisterOxpOptions,
  type RegisterPluginOptions,
  type RegisterVst3Options,
  type RegisteredOxp,
  type RegisteredPlugin,
  type RegisteredVst3,
  type RenderOptions,
  type RenderReport,
} from "@oxitone/protocol";
import {
  compile as nativeCompile,
  dispose as nativeDispose,
  exportMidi as nativeExportMidi,
  inspectAudio as nativeInspectAudio,
  renderAudio as nativeRenderAudio,
  renderWav as nativeRenderWav,
} from "@oxitone/native";
import { ProjectPluginState } from "./plugin-registrations.js";
import { Session, withTempEngine, type LoopRegion, type TransportPosition } from "./session.js";
import type { BarBeatPosition } from "../timing/time-signature.js";

/** Native session lifecycle, separate from project authoring state. */
export type ProjectCompileOptions = EngineOptions & CompileOptions;

export abstract class ProjectPlayback {
  private activeSession?: Session;
  private readonly pluginState = new ProjectPluginState();

  get registeredPlugins(): RegisterPluginOptions[] {
    return structuredClone(this.pluginState.plugins);
  }
  get registeredOxpPlugins(): RegisterOxpOptions[] {
    return structuredClone(this.pluginState.oxp);
  }
  get registeredVst3Plugins(): RegisterVst3Options[] {
    return structuredClone(this.pluginState.vst3);
  }
  get pluginPolicy(): EngineOptions["allowPlugins"] {
    return this.pluginState.policy;
  }
  get loadBuiltins(): boolean | undefined {
    return this.pluginState.loadBuiltins;
  }
  get registeredPluginUis(): PluginUiManifest[] {
    return structuredClone(this.pluginState.uis);
  }

  /** Set the default plugin trust policy for this project's engines (e.g. from `oxitone.json`). */
  withPluginPolicy(policy: NonNullable<EngineOptions["allowPlugins"]>): this {
    this.pluginState.policy = policy;
    return this;
  }

  /** Configure whether embedded built-in plugins are loaded (`false` for pure `.oxp` execution). */
  withLoadBuiltins(enabled: boolean): this {
    this.pluginState.loadBuiltins = enabled;
    return this;
  }

  /** Fluent authoring registration for a standalone `.oxp` package (solid or bundle). */
  withOxpRegistration(input: RegisterOxpOptions, options?: Pick<EngineOptions, "allowPlugins" | "loadBuiltins">): this {
    this.registerOxp(input, options);
    return this;
  }

  /** Verify and register a standalone `.oxp` package for this project's current and future engines. */
  registerOxp(
    input: RegisterOxpOptions,
    options: Pick<EngineOptions, "allowPlugins" | "loadBuiltins"> = {},
  ): RegisteredOxp {
    return this.pluginState.registerOxp(input, options, this.session);
  }

  withVst3Registration(input: RegisterVst3Options): this {
    this.registerVst3(input);
    return this;
  }

  /** Register an isolated class for this project's current and future native engines. */
  registerVst3(input: RegisterVst3Options): RegisteredVst3 {
    return this.pluginState.registerVst3(input, this.session);
  }

  /** Fluent authoring registration; signature policy and hash checks are identical to registerPlugin. */
  withPluginRegistration(input: RegisterPluginOptions): this {
    this.registerPlugin(input);
    return this;
  }

  /** Register a native Preview panel for an exact built-in or dynamic plugin version.
   * Layout validation is local to Preview: invalid layouts never reject valid audio.
   * Static imports are watched; UI metadata does not change the musical revision or saved project.
   */
  registerPluginUi(layout: PluginUiManifest): this {
    this.pluginState.registerUi(layout);
    return this;
  }

  /** Register trusted plugin code for this project's current and future engines. */
  registerPlugin(input: RegisterPluginOptions, options: Pick<EngineOptions, "allowPlugins"> = {}): RegisteredPlugin {
    return this.pluginState.registerPlugin(input, options, this.session);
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
    options = { assetBaseDir: this.assetBaseDir, ...this.pluginState.engineOptions(options), ...options };
    const engine = this.pluginState.createConfiguredEngine(options);
    let snapshot: ProjectSnapshot;
    try {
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
      this.pluginState.engineOptions(),
      this.pluginState.plugins,
      this.pluginState.vst3,
      this.pluginState.oxp,
    );
  }

  /** One-shot offline multi-format audio export on a temporary engine (`wav`, `flac`, `mp3`, `ogg`, `m4a`, `aac`). */
  async renderAudio(options: RenderOptions): Promise<RenderReport> {
    const snapshot = this.snapshot();
    return withTempEngine(
      (engine) => nativeRenderAudio(engine, snapshot, { assetBaseDir: this.assetBaseDir, ...options }),
      this.pluginState.engineOptions(),
      this.pluginState.plugins,
      this.pluginState.vst3,
      this.pluginState.oxp,
    );
  }

  /** Capture offline audio and events with the project's registered plugins and assets. */
  async inspectAudio(options: InspectAudioOptions): Promise<AudioInspection> {
    const snapshot = this.snapshot();
    return withTempEngine(
      (engine) => nativeInspectAudio(engine, snapshot, { assetBaseDir: this.assetBaseDir, ...options }),
      this.pluginState.engineOptions(),
      this.pluginState.plugins,
      this.pluginState.vst3,
      this.pluginState.oxp,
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
