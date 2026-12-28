import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { inspectDuringPlayback } from "../src/live-import.js";

const source = new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
const terminate = vi.fn();

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("location", { href: "https://example.test/worker.js" });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

it("makes worker creation failures recoverable without issuing a blocking import", async () => {
  vi.stubGlobal(
    "Worker",
    class {
      constructor() {
        throw new DOMException("not permitted", "SecurityError");
      }
    },
  );
  await expect(inspectDuringPlayback(source, new Uint8Array(4), "wav")).rejects.toMatchObject({
    code: "DeviceUnavailable",
    message: expect.stringMatching(/Pause/),
  });
  expect(vi.getTimerCount()).toBe(0);
});

it("terminates a stalled inspector before the producer times out", async () => {
  vi.stubGlobal(
    "Worker",
    class {
      postMessage = vi.fn();
      terminate = terminate;
    },
  );
  const result = expect(inspectDuringPlayback(source, new Uint8Array(4), "wav")).rejects.toMatchObject({
    code: "DeviceUnavailable",
  });
  await vi.advanceTimersByTimeAsync(59_999);
  await result;
  expect(terminate).toHaveBeenCalledTimes(1);
  expect(vi.getTimerCount()).toBe(0);
});

it("keeps decoder errors and releases the inspector on rejection", async () => {
  const error = { code: "SampleFormatUnsupported", message: "invalid WAV valid-bit count" };
  vi.stubGlobal(
    "Worker",
    class {
      onmessage?: (event: { data: unknown }) => void;
      terminate = terminate;
      postMessage() {
        this.onmessage?.({ data: { ok: false, error } });
      }
    },
  );
  await expect(inspectDuringPlayback(source, new Uint8Array(4), "wav")).rejects.toMatchObject(error);
  expect(terminate).toHaveBeenCalledTimes(1);
  expect(vi.getTimerCount()).toBe(0);
});
