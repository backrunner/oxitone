import assert from "node:assert/strict";

/**
 * The steepest sine in the score: D2 with its octave at 0.2, 0.254 at the fader, moves
 * 0.254 · 2π · (73.4 + 0.2 · 146.8) / 48000 = 0.0034 per frame. A restarted cycle jumps further.
 */
const MAX_STEP = 0.0036;

// This tap precedes saturation and ducking. The limit belongs to these sub patches
// at its scored level and pitch range. Drum transients can legitimately exceed it.
export function checkSubContinuity(wav: Buffer, frames: number) {
  // The inspection writer emits a canonical 44-byte stereo IEEE float header.
  assert.equal(wav.toString("ascii", 0, 4), "RIFF");
  assert.equal(wav.toString("ascii", 8, 16), "WAVEfmt ");
  assert.equal(wav.readUInt32LE(16), 16);
  assert.equal(wav.readUInt16LE(20), 3);
  assert.equal(wav.readUInt16LE(22), 2);
  assert.equal(wav.readUInt32LE(24), 48000);
  assert.equal(wav.readUInt16LE(34), 32);
  assert.equal(wav.toString("ascii", 36, 40), "data");
  assert.equal(wav.readUInt32LE(40), frames * 8);
  assert.equal(wav.length, 44 + frames * 8);
  let previous = 0,
    maxStep = 0,
    atFrame = 0;
  for (let i = 0; i < frames; i++) {
    const sample = wav.readFloatLE(44 + 8 * i);
    if (!Number.isFinite(sample) || sample !== wav.readFloatLE(48 + 8 * i)) {
      throw new Error(`Expected finite mono sub at frame ${i}`);
    }
    const step = Math.abs(sample - previous);
    if (step > maxStep) {
      maxStep = step;
      atFrame = i;
    }
    previous = sample;
  }
  assert(maxStep > 0 && maxStep <= MAX_STEP, `Unexpected sub step ${maxStep} at frame ${atFrame}`);
  return { maxStep, atFrame };
}
