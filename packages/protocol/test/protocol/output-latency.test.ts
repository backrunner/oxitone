import { expect, it } from "vitest";
import { outputLatencySchema } from "../../src/engine/options.js";

const latency = {
  projectSampleRate: 48_000,
  deviceSampleRate: 47_999.75,
  frames: "803",
  seconds: 803 / 48_000,
  breakdown: {
    ring: "512",
    resampler: "129",
    deviceBuffer: "128",
    safetyOffset: "10",
    deviceLatency: "24",
  },
};

it("keeps the exact negotiated clock alongside project-rate frame counts", () => {
  expect(outputLatencySchema.parse(latency)).toEqual(latency);
});

it("requires both valid clocks and a whole-number project rate", () => {
  for (const value of [undefined, 0, -1, Infinity, NaN]) {
    for (const key of ["projectSampleRate", "deviceSampleRate"]) {
      expect(outputLatencySchema.safeParse({ ...latency, [key]: value }).success).toBe(false);
    }
  }
  expect(outputLatencySchema.safeParse({ ...latency, projectSampleRate: 47_999.75 }).success).toBe(false);
});
