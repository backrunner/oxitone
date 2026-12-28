import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { WebAudioSession } from "../src/session.js";

class Producer {
  onmessage?: (event: { data: unknown }) => void;
  terminate = vi.fn();
  requests: number[] = [];
  postMessage({ id, type }: { id: number; type: string }) {
    if (type === "init") {
      void Promise.resolve().then(() => this.onmessage?.({ data: { id, ok: true } }));
    } else {
      this.requests.push(id);
    }
  }
  reply(result: Record<string, unknown>) {
    this.onmessage?.({ data: { id: this.requests.shift(), ...result } });
  }
}

let producer: Producer;
let session: WebAudioSession;

beforeEach(async () => {
  vi.useFakeTimers();
  vi.stubGlobal("crossOriginIsolated", true);
  vi.stubGlobal("location", { href: "https://example.test/" });
  const worker = vi.fn(Producer);
  vi.stubGlobal("Worker", worker);
  vi.stubGlobal(
    "AudioWorkletNode",
    class {
      connect = vi.fn();
      disconnect = vi.fn();
    },
  );
  const context = {
    sampleRate: 48000,
    audioWorklet: { addModule: async () => {} },
  } as unknown as AudioContext;
  session = await WebAudioSession.create({ context, wasmUrl: "/engine.wasm" });
  producer = worker.mock.instances[0]!;
});

afterEach(async () => {
  await session?.dispose();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("allows consecutive 45 s inspection failures without timing out queued commands", async () => {
  const fault = vi.fn();
  session.onFault = fault;
  const imports = [1, 2].map(() => session.importSample(new Uint8Array(4), "wav").catch((e) => e.code));
  const state = session.state().catch((e) => e.code);
  for (const result of imports) {
    await vi.advanceTimersByTimeAsync(45_000);
    producer.reply({ ok: false, error: { code: "DeviceUnavailable", message: "inspection timed out" } });
    expect(await result).toBe("DeviceUnavailable");
  }
  producer.reply({ ok: true, value: { state: "playing" } });
  expect(await state).toEqual({ state: "playing" });
  expect(fault).not.toHaveBeenCalled();
  expect(producer.terminate).not.toHaveBeenCalled();
  expect(vi.getTimerCount()).toBe(0);
});

it("fails the session after 60 s with no progress even if more requests arrive", async () => {
  const fault = vi.fn();
  session.onFault = fault;
  const first = session.state().catch((e) => e.code);
  await vi.advanceTimersByTimeAsync(59_999);
  const later = session.pause().catch((e) => e.code);
  expect(fault).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(fault).toHaveBeenCalledTimes(1);
  expect(producer.terminate).toHaveBeenCalledTimes(1);
  expect(await first).toBe("RealtimeFault");
  expect(await later).toBe("RealtimeFault");
  expect(vi.getTimerCount()).toBe(0);
});

it("clears the watchdog and rejects every queued request on disposal", async () => {
  const pending = [session.state(), session.pause()].map((result) => result.catch((e) => e.code));
  await session.dispose();
  expect(await Promise.all(pending)).toEqual(["InvalidProject", "InvalidProject"]);
  expect(vi.getTimerCount()).toBe(0);
});
