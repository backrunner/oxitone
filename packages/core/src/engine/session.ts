import {
  ErrorCode,
  OxitoneError,
  frameToWire,
  type EngineDiagnostics,
  type EntityId,
  type MidiExportOptions,
  type MidiExportReport,
  type OutputLatency,
  type ProjectSnapshot,
  type CompileOptions,
  type RenderOptions,
  type AudioInspection,
  type InspectAudioOptions,
  type RenderReport,
  type TransportCommand,
  type TransportState,
  type EngineOptions,
  type RegisterPluginOptions,
  type RegisteredPlugin,
  type RegisterOxpOptions,
  type RegisteredOxp,
  type RegisterVst3Options,
  type RegisteredVst3,
  type Vst3InstanceTarget,
  type Vst3InstanceInventory,
  type Vst3InstanceResult,
  type Vst3ControlCommand,
  type PluginDiagnostics,
} from "@oxitone/protocol";
import {
  createEngine,
  compile as nativeCompile,
  dispose as nativeDispose,
  enqueueTransport,
  exportMidi as nativeExportMidi,
  getDiagnostics as nativeGetDiagnostics,
  getOutputLatency as nativeGetOutputLatency,
  renderAudio as nativeRenderAudio,
  inspectAudio as nativeInspectAudio,
  renderWav as nativeRenderWav,
  setParameter as nativeSetParameter,
  type EngineHandle,
  registerPlugin as nativeRegisterPlugin,
  registerOxp as nativeRegisterOxp,
  registerVst3 as nativeRegisterVst3,
  getVst3Instances,
  controlVst3Instance,
  getPluginDiagnostics,
} from "@oxitone/native";
import { positionFields, type TransportPosition } from "../timing/transport-position.js";
import { Vst3AutomationRecorder, type Vst3RecordingOptions } from "./vst3-recording.js";
export type { TransportPosition } from "../timing/transport-position.js";

/** Absolute sample-frame loop region. End is exclusive. */
export type LoopRegion = { startFrame: bigint | number; endFrame: bigint | number };

/**
 * Live engine session holding an `engineId` (04-api-contracts.md §Facade 与
 * commands). Created by `Project.compile()` / `Project.play()`; transport
 * and `setParameter` act on the engine's compiled graph. The first `play()`
 * starts realtime output on the configured CoreAudio device; before that
 * the transport advances offline state only (used by `renderWav`).
 */
export class Session {
  private disposedValue = false;
  /** @internal Use `Project.compile()` instead. */
  constructor(
    private readonly engine: EngineHandle,
    private readonly snapshotProvider: () => ProjectSnapshot,
    private compiledSnapshot: ProjectSnapshot,
    private readonly compileOptions: CompileOptions = {},
  ) {}

  get engineId(): string {
    return this.engine.id;
  }

  get disposed(): boolean {
    return this.disposedValue;
  }
  get revision(): bigint {
    return BigInt(this.compiledSnapshot.revision);
  }

  registerPlugin(options: RegisterPluginOptions): RegisteredPlugin {
    this.assertActive();
    return nativeRegisterPlugin(this.engine, options);
  }
  registerOxp(options: RegisterOxpOptions): RegisteredOxp {
    this.assertActive();
    return nativeRegisterOxp(this.engine, options);
  }
  registerVst3(options: RegisterVst3Options): RegisteredVst3 {
    this.assertActive();
    return nativeRegisterVst3(this.engine, options);
  }

  /** Stable instance targets for the current accepted graph generation. */
  vst3Instances(): Vst3InstanceInventory {
    this.assertActive();
    return getVst3Instances(this.engine);
  }

  /** Audition or capture a live instance. Persist captured state through an explicit authoring edit. */
  async controlVst3Instance(
    target: Vst3InstanceTarget,
    command: Vst3ControlCommand,
    options: { timeoutMs?: number } = {},
  ): Promise<Vst3InstanceResult> {
    this.assertActive();
    return controlVst3Instance(this.engine, { ...target, instanceControlVersion: 1, command, ...options });
  }

  pluginDiagnostics(): PluginDiagnostics[] {
    this.assertActive();
    return getPluginDiagnostics(this.engine);
  }
  /** Record selected vendor parameters on this graph; stop before pausing playback. */
  async recordVst3Automation(
    target: Vst3InstanceTarget,
    options: Vst3RecordingOptions,
  ): Promise<Vst3AutomationRecorder> {
    this.assertActive();
    return Vst3AutomationRecorder.start(this, target, options);
  }

  private assertActive(): void {
    if (this.disposedValue) throw new OxitoneError(ErrorCode.InvalidProject, "session has been disposed");
  }

  /** Compile the current authoring snapshot on the same engine; rejection preserves the previous graph. */
  async update(): Promise<this> {
    this.assertActive();
    const snapshot = nativeCompile(this.engine, this.snapshotProvider(), this.compileOptions);
    this.compiledSnapshot = snapshot;
    return this;
  }

  private async transport(
    command: TransportCommand["command"],
    position?: TransportPosition,
    loop?: LoopRegion,
  ): Promise<TransportState> {
    this.assertActive();
    const loopRegion =
      loop === undefined
        ? undefined
        : {
            startFrame: frameToWire(loop.startFrame),
            endFrame: frameToWire(loop.endFrame),
          };
    return enqueueTransport(this.engine, { command, ...positionFields(position, this.compiledSnapshot), loopRegion });
  }

  /** Start playback (optionally from a position). The first call opens the
   * output device and starts realtime audio. */
  async play(position?: TransportPosition, loop?: LoopRegion): Promise<TransportState> {
    return this.transport("play", position, loop);
  }

  async pause(): Promise<TransportState> {
    return this.transport("pause");
  }

  async stop(): Promise<TransportState> {
    return this.transport("stop");
  }

  /** Move the transport cursor (voices/DSP state are flushed). */
  async seek(position: TransportPosition): Promise<TransportState> {
    return this.transport("seek", position);
  }

  /**
   * Ring horizon + device output latency breakdown (project-rate frames +
   * seconds). Requires an active realtime session (call `play()` first).
   */
  async outputLatency(): Promise<OutputLatency> {
    this.assertActive();
    return nativeGetOutputLatency(this.engine);
  }

  /**
   * Realtime counters, `engineLoad` EMA, ring occupancy, block-time
   * percentiles, and the diagnostic events raised since the last call.
   * Requires an active realtime session.
   */
  async diagnostics(): Promise<EngineDiagnostics> {
    this.assertActive();
    return nativeGetDiagnostics(this.engine);
  }

  /**
   * Queue a physical-value parameter event; validated against the compiled
   * graph and applied to subsequent offline renders.
   */
  async setParameter(entityId: EntityId, parameterId: string, value: number, atFrame?: bigint | number): Promise<void> {
    this.assertActive();
    nativeSetParameter(this.engine, entityId, parameterId, value, atFrame);
  }

  /** Offline WAV export of the last successfully compiled snapshot. */
  async renderWav(options: RenderOptions): Promise<RenderReport> {
    this.assertActive();
    return nativeRenderWav(this.engine, this.compiledSnapshot, {
      assetBaseDir: this.compileOptions.assetBaseDir,
      ...options,
    });
  }

  /** Offline multi-format audio export of the last successfully compiled snapshot. */
  async renderAudio(options: RenderOptions): Promise<RenderReport> {
    this.assertActive();
    return nativeRenderAudio(this.engine, this.compiledSnapshot, {
      assetBaseDir: this.compileOptions.assetBaseDir,
      ...options,
    });
  }

  /** Inspect the compiled snapshot with this session's queued parameter events. */
  async inspectAudio(options: InspectAudioOptions): Promise<AudioInspection> {
    this.assertActive();
    return nativeInspectAudio(this.engine, this.compiledSnapshot, {
      assetBaseDir: this.compileOptions.assetBaseDir,
      ...options,
    });
  }

  /** SMF Type 1 export of the last successfully compiled snapshot. */
  async exportMidi(options: MidiExportOptions): Promise<MidiExportReport> {
    this.assertActive();
    return nativeExportMidi(this.engine, this.compiledSnapshot, options);
  }

  /** Release the native engine. Further calls fail with `InvalidProject`. */
  async dispose(): Promise<void> {
    if (this.disposedValue) return;
    nativeDispose(this.engine);
    this.disposedValue = true;
  }
}

/** @internal Create a throwaway engine around one snapshot call. */
export async function withTempEngine<T>(
  run: (engine: EngineHandle) => T,
  options?: EngineOptions,
  plugins: readonly RegisterPluginOptions[] = [],
  vst3Plugins: readonly RegisterVst3Options[] = [],
  oxpPlugins: readonly RegisterOxpOptions[] = [],
): Promise<T> {
  const engine = createEngine(options);
  try {
    for (const plugin of plugins) nativeRegisterPlugin(engine, plugin);
    for (const oxp of oxpPlugins) nativeRegisterOxp(engine, oxp);
    for (const plugin of vst3Plugins) nativeRegisterVst3(engine, plugin);
    return run(engine);
  } finally {
    nativeDispose(engine);
  }
}
