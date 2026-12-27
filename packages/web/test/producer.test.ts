import { describe, expect, it } from "vitest";
import { PcmProducer } from "../src/producer.js";
import { PcmRing, RUNNING, UNDERRUNS } from "../src/ring.js";

function stream(size: number) {
  const data = new Float32Array(size);
  let frame = 0;
  return {
    data,
    process() {
      for (let i = 0; i < size; i++) data[i] = ++frame;
      return [data, data] as const;
    },
  };
}

describe("Web Audio worker prefill", () => {
  it("queues another whole block before a horizon-sized block drains", () => {
    const source = stream(2048);
    const producer = new PcmProducer(2048);
    const ring = PcmRing.create(4096);
    producer.fill(source, ring, 2048);
    Atomics.store(ring.header, RUNNING, 1);
    ring.read(new Float32Array(128), new Float32Array(128));
    producer.fill(source, ring, 2048);
    expect(ring.buffered()).toBe(4096 - 128);
    const left = new Float32Array(2048);
    ring.read(left, new Float32Array(left.length));
    expect(left[0]).toBe(129);
    expect(left.at(-1)).toBe(2176);
    expect(Atomics.load(ring.header, UNDERRUNS)).toBe(0);
  });

  it.each([197, 512])("preserves a split %i-frame block across control work and discards it on flush", (size) => {
    const producer = new PcmProducer(size);
    const ring = PcmRing.create(512);
    const source = stream(size);
    const left = new Float32Array(128);
    const right = new Float32Array(128);
    Atomics.store(ring.header, RUNNING, 1);
    for (let n = 0; n < 20; n++) {
      producer.fill(source, ring, 512);
      expect(ring.buffered()).toBe(512);
      source.data.fill(-1);
      ring.read(left, right);
      expect(left).toEqual(Float32Array.from({ length: 128 }, (_, i) => 128 * n + i + 1));
      expect(right).toEqual(left);
    }
    ring.flush();
    producer.flush();
    ring.read(left, right);
    producer.fill(stream(size), ring, 512);
    Atomics.store(ring.header, RUNNING, 1);
    ring.read(left, right);
    expect(left[0]).toBe(1);
    expect(left[127]).toBe(128);
    expect(Atomics.load(ring.header, UNDERRUNS)).toBe(0);
  });
});
