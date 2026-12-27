import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";

/** Observe one complete loop without seeking. Save the timeline even on underruns. */
export async function measureLoop(page, output, initialUnderruns) {
  const start = performance.now();
  const trace = [];
  let duration;
  let peak = 0;
  let previous = 0;
  while (true) {
    const point = await page.evaluate(async () => {
      const { analyser, session } = window.oxitone;
      const state = await session.state();
      const data = new Float32Array(1024);
      analyser.getFloatTimeDomainData(data);
      let peak = 0;
      for (const sample of data) peak = Math.max(peak, Math.abs(sample));
      return {
        cursor: Number(state.cursor),
        end: Number(state.contentEndFrame),
        playing: state.state === "playing" && !state.faulted,
        peak,
        ...session.diagnostics(),
      };
    });
    assert(point.playing && point.running, "playback stopped before the loop ended");
    assert(Number.isFinite(point.peak));
    peak = Math.max(peak, point.peak);
    const seconds = point.cursor / point.sampleRate;
    const elapsed = (performance.now() - start) / 1000;
    duration ??= point.end / point.sampleRate;
    assert(duration > 0 && duration === point.end / point.sampleRate);
    assert(elapsed < 2 * duration + 10, "audio cursor stalled");
    if (!trace.length) assert(seconds < 0.1 * duration, "playback did not begin near frame zero");
    trace.push({ elapsed, seconds, ...point });
    if (seconds < previous) {
      assert(previous > 0.9 * duration && seconds < 0.1 * duration, "unexpected backwards seek");
      break;
    }
    previous = seconds;
    await page.waitForTimeout(450);
  }
  await writeFile(new URL("full-browser-trace.json", output), JSON.stringify(trace) + "\n");
  assert(peak > 0.01, "silent playback");
  return {
    peak,
    duration,
    elapsed: trace.at(-1).elapsed,
    maxBufferedFrames: Math.max(...trace.map((point) => point.bufferedFrames)),
    newUnderruns: trace.at(-1).underruns - initialUnderruns,
  };
}
