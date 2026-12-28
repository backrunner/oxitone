import { WebRuntimeError } from "./errors.js";
import { WasmRuntime } from "./runtime.js";
import type { SampleFormat, WasmSampleInfo } from "./types.js";

interface Inspection {
  bytes: Uint8Array<ArrayBuffer>;
  info: WasmSampleInfo;
}

type Reply = ({ ok: true } & Inspection) | { ok: false; error: { code: string; message: string } };

export async function inspectSample(
  module: WebAssembly.Module,
  bytes: Uint8Array<ArrayBuffer>,
  format: SampleFormat,
): Promise<Inspection> {
  const engine = await WasmRuntime.create(module);
  try {
    return { bytes, info: engine.importSample(bytes, format) };
  } finally {
    engine.dispose();
  }
}

/** A short-lived instance of this same worker validates the sample. The
 * producer's timer keeps running while the serialized control queue waits. */
export async function inspectDuringPlayback(
  module: WebAssembly.Module,
  bytes: Uint8Array<ArrayBuffer>,
  format: SampleFormat,
): Promise<Inspection> {
  let worker: Worker | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unavailable = () =>
    new WebRuntimeError(
      "DeviceUnavailable",
      "Sample inspection worker unavailable. Pause playback to import this sample.",
    );
  try {
    worker = new Worker(globalThis.location.href, { type: "module", name: "oxitone-sample-inspection" });
    const inspector = worker;
    return await new Promise<Inspection>((resolve, reject) => {
      // Fail a non-responsive child before the session's 60 s watchdog
      // would terminate the producer and the currently playing graph.
      timer = setTimeout(() => reject(unavailable()), 45_000);
      inspector.onmessage = ({ data }: MessageEvent<Reply>) => {
        if (data.ok) resolve(data);
        else reject(new WebRuntimeError(data.error.code, data.error.message));
      };
      inspector.onerror = (event) => {
        event.preventDefault();
        reject(unavailable());
      };
      inspector.onmessageerror = () => reject(unavailable());
      inspector.postMessage({ type: "inspect", module, bytes, format }, [bytes.buffer]);
    });
  } catch (error) {
    throw error instanceof WebRuntimeError ? error : unavailable();
  } finally {
    clearTimeout(timer);
    worker?.terminate();
  }
}
