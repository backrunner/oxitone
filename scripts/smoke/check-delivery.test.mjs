import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const dir = mkdtempSync(join(tmpdir(), "oxitone-delivery-"));
const command = fileURLToPath(new URL("./check-delivery.mjs", import.meta.url));
after(() => rmSync(dir, { recursive: true, force: true }));

function wav(name, rate, frames, sample) {
  const bytes = Buffer.alloc(44 + 8 * frames);
  bytes.write("RIFF");
  bytes.writeUInt32LE(bytes.length - 8, 4);
  bytes.write("WAVEfmt ", 8);
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(3, 20);
  bytes.writeUInt16LE(1, 22);
  bytes.writeUInt32LE(rate, 24);
  bytes.writeUInt32LE(rate * 8, 28);
  bytes.writeUInt16LE(8, 32);
  bytes.writeUInt16LE(64, 34);
  bytes.write("data", 36);
  bytes.writeUInt32LE(frames * 8, 40);
  for (let i = 0; i < frames; i++) bytes.writeDoubleLE(sample(i), 44 + i * 8);
  const file = join(dir, name + ".wav");
  writeFileSync(file, bytes);
  return file;
}

function run(expected, ...args) {
  const result = spawnSync(process.execPath, [command, ...args], { encoding: "utf8" });
  assert.equal(result.status, expected, result.stderr + result.stdout);
  return result.stdout
    .trim()
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line));
}

test("detects intersample overload with every sample below full scale", () => {
  const file = wav("between samples", 48_000, 48_001, (i) => 1.12 * Math.cos((i * Math.PI) / 2 + Math.PI / 4));
  const original = readFileSync(file);
  const [report] = run(0, file);
  assert.equal(report.aboveFullScaleSamples, 0);
  assert.ok(report.samplePeakDbfs < -2);
  assert.ok(report.truePeakDbtp > 0.8);
  assert.equal(report.exceedsCeiling, true);
  assert.equal(report.frames, 48_001);
  assert.equal(report.sourceBitDepth, 64);
  assert.ok(Number.isFinite(report.integratedLufs));
  run(2, "--ceiling", "0", file);
  assert.deepEqual(readFileSync(file), original);
});

test("counts float64 values above full scale and checks a padded short file at 384 kHz", () => {
  const file = wav("short", 384_000, 7, (i) => (i === 6 ? 1 + 2 ** -30 : 0));
  const [report] = run(2, "--ceiling", "-1", file);
  assert.equal(report.sampleRate, 384_000);
  assert.equal(report.frames, 7);
  assert.equal(report.aboveFullScaleSamples, 1);
  assert.ok(report.samplePeakDbfs > 0);
  assert.ok(report.truePeakDbtp >= report.samplePeakDbfs);
});

test("reports silence and low-level PCM without changing the sample rate", () => {
  const silent = wav("zero", 44_100, 1024, () => 0);
  const quiet = wav("quiet", 96_000, 96_000, (i) => 2 ** -20 * Math.sin((i * Math.PI) / 48));
  const [a, b] = run(0, "--ceiling", "-1", silent, quiet);
  assert.equal(a.truePeakDbtp, null);
  assert.equal(a.samplePeakDbfs, null);
  assert.equal(a.integratedLufs, null);
  assert.equal(a.exceedsCeiling, false);
  assert.equal(b.durationSeconds, 1);
  assert.equal(b.sampleRate, 96_000);
  assert.ok(Math.abs(b.samplePeakDbfs + 120.412) < 0.001);
  assert.ok(b.truePeakDbtp < -120);
});

test("rejects bad input, continues with other files and validates the ceiling", () => {
  const broken = join(dir, "missing.wav");
  const nonfinite = wav("nan", 48_000, 4096, () => NaN);
  const valid = wav("valid", 48_000, 24000, () => 0.5);
  const [a, b, c] = run(1, broken, nonfinite, valid);
  assert.ok(a.error);
  assert.ok(b.error);
  assert.equal(c.frames, 24000);
  assert.equal(c.exceedsCeiling, false);
  run(2, "--ceiling", "-8", valid);
  assert.deepEqual(run(1, "--ceiling", "0oops", valid), []);
  assert.deepEqual(run(1, "--ceiling", "NaN", valid), []);
  assert.deepEqual(run(1), []);
});
