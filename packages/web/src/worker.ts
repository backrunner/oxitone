import { inspectDuringPlayback, inspectSample } from "./live-import.js";
import { stageSample } from "./upload.js";
import { loadWasmModule, WasmRuntime } from "./runtime.js";
import { ACK, EPOCH, RUNNING, PcmRing, renderTarget } from "./ring.js";
import { PcmProducer } from "./producer.js";
import { PresentationCursor } from "./presentation.js";
import type { ProjectSnapshot } from "@oxitone/protocol";
import type { SampleFormat, WasmTransport } from "./types.js";
interface Request {
  id: number;
  type: string;
  [key: string]: unknown;
}
const scope = globalThis as unknown as {
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(message: unknown, transfer?: Transferable[]): void;
};
let wasmModule: WebAssembly.Module | undefined;
let engine: WasmRuntime | undefined, ring: PcmRing | undefined;
let producer: PcmProducer | undefined;
let sampleRate = 0,
  horizon = 0,
  targetFrames = 0,
  playing = false,
  primed = false;
const cursor = new PresentationCursor();
let serial = Promise.resolve();
let timer: ReturnType<typeof setTimeout> | undefined;

function audibleFrame(): bigint {
  return cursor.current(ring!);
}
function flush(at: bigint): void {
  producer?.flush();
  ring!.flush();
  cursor.reset(ring!, at);
  primed = false;
}
function pump(): void {
  timer = setTimeout(pump, 4);
  fill(targetFrames);
}
function fill(target: number): void {
  if (!engine || !ring || !producer || !playing || Atomics.load(ring.header, ACK) !== Atomics.load(ring.header, EPOCH))
    return;
  try {
    producer.fill(engine, ring, target);
    if (!primed) {
      primed = true;
      Atomics.store(ring.header, RUNNING, 1);
    }
  } catch (error) {
    playing = false;
    Atomics.store(ring.header, RUNNING, 0);
    scope.postMessage({ type: "fault", error: { code: "RealtimeFault", message: String(error) } });
  }
}
async function handle(request: Request): Promise<unknown> {
  if (request.type === "init") {
    wasmModule = await loadWasmModule(request.wasmUrl as string);
    engine = await WasmRuntime.create(wasmModule);
    ring = new PcmRing(request.buffer as SharedArrayBuffer, request.frames as number);
    sampleRate = request.sampleRate as number;
    horizon = renderTarget(sampleRate, ring.frames);
    targetFrames = horizon;
    pump();
    return null;
  }
  if (!engine || !ring) throw new Error("Worker is not initialized");
  switch (request.type) {
    case "importSample": {
      const bytes = request.bytes as Uint8Array<ArrayBuffer>;
      const format = request.format as SampleFormat;
      if (!playing) return engine.importSample(bytes, format);
      const target = Math.min(ring.frames, horizon * 2);
      fill(target);
      const inspected = await inspectDuringPlayback(wasmModule!, bytes, format);
      return stageSample(engine, inspected.bytes, inspected.info, () => fill(target));
    }
    case "compile": {
      const snapshot = request.snapshot as ProjectSnapshot;
      const nextTarget = renderTarget(sampleRate, ring.frames, request.buffering);
      if (snapshot.sampleRate !== sampleRate) throw new Error("Project sampleRate must match AudioContext.sampleRate");
      if (snapshot.blockSize > horizon) throw new Error("Project blockSize exceeds the Web Audio render horizon");
      fill(Math.min(ring.frames, horizon * 2));
      const state = engine.compileSnapshot(snapshot); // failure keeps previous graph and ring
      producer = new PcmProducer(state.blockSize);
      targetFrames = nextTarget;
      const at = audibleFrame();
      flush(at);
      engine.transport({ command: "seek", frame: at });
      return engine.state();
    }
    case "transport": {
      const options = request.options as WasmTransport;
      // Validate without disturbing buffered audio; rewind play/pause to audible position.
      const at = audibleFrame();
      const adjusted = options.command === "play" && options.frame === undefined ? { ...options, frame: at } : options;
      const state = engine.transport(adjusted);
      flush(options.command === "stop" ? 0n : options.frame === undefined ? at : BigInt(options.frame));
      playing = state.state === "playing";
      if (options.command === "pause") engine.transport({ command: "seek", frame: at });
      if (options.command === "play") cursor.loop = options.loop;
      if (options.command === "stop") cursor.loop = undefined;
      return engine.state();
    }
    case "setParameter":
      engine.setParameter(
        request.entityId as string,
        request.parameterId as string,
        request.value as number,
        request.atFrame as bigint | undefined,
      );
      return null;
    case "state":
      return { ...engine.state(), cursor: audibleFrame().toString() };
    case "dispose":
      playing = false;
      flush(0n);
      if (timer) clearTimeout(timer);
      engine.dispose();
      return null;
    default:
      throw new Error("Unknown Web Audio worker request");
  }
}
scope.onmessage = ({ data }) => {
  serial = serial.then(async () => {
    try {
      if (data.type === "inspect" && !engine) {
        const result = await inspectSample(
          data.module as WebAssembly.Module,
          data.bytes as Uint8Array<ArrayBuffer>,
          data.format as SampleFormat,
        );
        scope.postMessage({ ok: true, ...result }, [result.bytes.buffer]);
        return;
      }
      scope.postMessage({ id: data.id, ok: true, value: await handle(data) });
    } catch (error) {
      scope.postMessage({
        id: data.id,
        ok: false,
        error: {
          code: typeof error === "object" && error && "code" in error ? error.code : "InvalidProject",
          message: error instanceof Error ? error.message : String(error),
        },
      });
    }
  });
};
