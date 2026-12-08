import { beatToWire, projectSnapshotSchema } from "@oxitone/protocol";
import { WasmRuntime, frameString } from "./runtime.js";
import type { ProjectInput, WasmState } from "./types.js";

export { frameString };

export function snapshotOf(input: ProjectInput) {
  return projectSnapshotSchema.parse("snapshot" in input ? input.snapshot() : input);
}

/** One import-free Rust engine per Wasm instance. All control methods are synchronous. */
export class WasmEngine extends WasmRuntime {
  static override async create(source: BufferSource | WebAssembly.Module | string | URL): Promise<WasmEngine> {
    return new WasmEngine(await WasmRuntime.instantiate(source));
  }

  compile(input: ProjectInput): WasmState {
    return this.compileSnapshot(snapshotOf(input));
  }

  resolveBeatDuration(input: ProjectInput, startBeat: number, durationSeconds: number): number {
    const beats = this.command<{ numerator: number; denominator: number }>({
      type: "resolveBeatDuration",
      snapshot: snapshotOf(input),
      startBeat: beatToWire(startBeat),
      durationSeconds,
    });
    return beats.numerator / beats.denominator;
  }
}
