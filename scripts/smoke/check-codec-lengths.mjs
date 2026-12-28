// Extended offline check. Exercise both sides of common encoder packet and
// DSP block boundaries, including clips shorter than one resampled frame.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { Project } from "../../packages/core/dist/index.js";
import { inspectSample, renderAudio } from "../../packages/native/dist/index.js";

const rates = [
  8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 47999, 48000, 88200, 96000, 176400, 192000, 352800, 384000,
];
const formats = ["wav", "flac", "mp3", "ogg"];
if (process.platform === "darwin") formats.push("m4a", "aac");

function lengths(rate) {
  const edges = [128, 512, 576, 1024, 1152, 2048, 4096];
  return [1, 2, 3, 4, 5, 7, 15, 16, 31, 63, 301, ...edges.flatMap((n) => [n - 1, n, n + 1]), rate, rate + 37];
}

// Core Audio may infer an extra packet from CBR Info alone. The one-second
// 16 and 32 kHz cases require an exact sample count in the ID3 comment too.
function checkMacMp3(source, output, sampleRate, frames) {
  execFileSync("/usr/bin/afconvert", ["-f", "WAVE", "-d", "LEF32", source, output]);
  const decoded = inspectSample(output);
  assert.equal(decoded.channels, 2, source);
  assert.equal(decoded.sampleRate, sampleRate, source);
  assert.equal(Number(decoded.frames), frames, source);
}

export function checkCodecLengths({ engine, input, inspect, file, decode }) {
  const info = inspectSample(input);
  const targets = formats.map((format) => ({ format, path: file("short." + format) }));
  // At the lowest CBR target, a normal audio packet is too small for LAME's
  // Info frame. Verify the independent decoder trims these files too.
  const lowMp3 = file("short-low.mp3");
  targets.push({ format: "mp3", path: lowMp3, bitrateKbps: 8 });
  for (const rate of rates) {
    const project = new Project({ sampleRate: rate, blockSize: 128, seed: 124 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: input });
    project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
    const snapshot = project.snapshot();
    const sizes = lengths(rate);
    const padding = [];
    for (const frames of sizes) {
      const report = renderAudio(engine, snapshot, {
        path: targets[0].path,
        end: { frames: String(frames) },
        tailSeconds: 0,
        formats: targets,
      });
      assert.equal(report.files.length, targets.length);
      for (const result of report.files) {
        const { path, format, sampleRate, durationSeconds } = result;
        const label = `${rate} Hz, ${frames} frames, ${format}, ${result.targetBitrateKbps ?? "-"} kbps`;
        if (path === lowMp3) assert.equal(result.targetBitrateKbps, sampleRate >= 32000 ? 32 : 8, label);
        if (format === "flac" || format === "wav") assert.equal(sampleRate, rate, label);
        const expected = Math.max(1, Math.round((frames * sampleRate) / rate));
        assert.equal(Math.round(durationSeconds * sampleRate), expected, label);
        const parsed = inspect(path);
        assert.equal(parsed.sampleRate, sampleRate, label);
        assert.equal(parsed.format, format, label);
        assert.equal(parsed.channels, 2, label);
        const actual = Number(parsed.frames);
        // FFmpeg 9 can give H.263 and MP3 identical probe scores for a five-packet
        // clip. Keep automatic format detection above and select the audio demuxer here.
        const pcm = decode(path, format === "mp3" ? "mp3" : undefined);
        assert.equal(pcm.length, actual * 2, label);
        if (process.platform === "darwin" && format === "mp3" && frames === rate)
          checkMacMp3(path, file(`coreaudio-${rate}-${path === lowMp3 ? "low" : "default"}.wav`), sampleRate, expected);
        if (format === "mp3" && rate === 47_999 && frames === 4096) {
          const script = fileURLToPath(new URL("./check-delivery.mjs", import.meta.url));
          const delivery = JSON.parse(execFileSync(process.execPath, [script, path], { encoding: "utf8" }));
          assert.equal(delivery.frames, actual, label);
          assert.equal(delivery.sampleRate, sampleRate, label);
        }
        if (format === "aac") {
          assert(actual >= expected && actual <= expected + 4096, label);
          padding.push(actual - expected);
        } else {
          assert.equal(actual, expected, label);
        }
      }
    }
    console.log(
      JSON.stringify({
        lengthRate: rate,
        lengths: sizes.length,
        formats,
        lowBitrateMp3: sizes.length,
        files: sizes.length * targets.length,
        adtsExtraFrames: padding.length ? [Math.min(...padding), Math.max(...padding)] : undefined,
      }),
    );
  }
}
