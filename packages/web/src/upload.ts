import { WebRuntimeError } from "./errors.js";
import type { WasmRuntime } from "./runtime.js";
import type { SampleFormat, WasmSampleInfo } from "./types.js";

export const MAX_INPUT_BYTES = 64 * 1024 * 1024;
// A full-size stereo WAV returned by renderWav includes a 44-byte header.
export const MAX_SAMPLE_BYTES = 256 * 1024 * 1024 + 44;
const CHUNK = 8 * 1024 * 1024;

export function checkSampleSize(size: number): void {
  if (size > MAX_SAMPLE_BYTES)
    throw new WebRuntimeError("BudgetExceeded", "Wasm sample exceeds 256 MiB plus the WAV header");
}

/** An import is synchronous within the producer. No control command may
 * interleave with continuation chunks, and no partial asset is published. */
export function uploadSample(
  runtime: Pick<WasmRuntime, "command">,
  bytes: Uint8Array,
  format: SampleFormat,
): WasmSampleInfo {
  const totalBytes = bytes.byteLength;
  checkSampleSize(totalBytes);
  if (totalBytes <= MAX_INPUT_BYTES) return runtime.command({ type: "importSample", format }, bytes);

  try {
    for (let offset = 0; offset < totalBytes; offset += CHUNK) {
      const chunk = bytes.subarray(offset, offset + CHUNK);
      const result = runtime.command<WasmSampleInfo | null>(
        { type: "importSampleChunk", format, offset, totalBytes },
        chunk,
      );
      if (result !== null) {
        if (offset + chunk.byteLength !== totalBytes)
          throw new WebRuntimeError("ProtocolVersionUnsupported", "Wasm completed a partial sample");
        return result;
      }
    }
    throw new WebRuntimeError("InvalidProject", "Wasm sample import did not complete");
  } catch (error) {
    // Allocation can fail in the JS bridge before a chunk reaches Rust.
    try {
      runtime.command({ type: "cancelSampleImport" });
    } catch {
      // Preserve the original error even if the instance trapped.
    }
    throw error;
  }
}
