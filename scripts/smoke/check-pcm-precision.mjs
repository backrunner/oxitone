// Integer delivery and floating-point decode use the same stereo tone fixture.
// Grid membership tests for unintended quantization, not effective codec resolution.
import assert from "node:assert/strict";

const round = (n) => Math.round(n * 1000) / 1000;

// Compare the actual integer grid to the unquantized output of the same
// graph. A rate conversion would introduce filter error, so exclude it.
export function quantization(samples, master, bits) {
  assert.equal(samples.length, master.length);
  const scale = 2 ** (bits - 1);
  let sum = 0,
    squared = 0,
    peak = 0;
  for (let i = 0; i < samples.length; i++) {
    assert(Number.isInteger(samples[i] * scale));
    const error = (samples[i] - master[i]) * scale;
    sum += error;
    squared += error * error;
    peak = Math.max(peak, Math.abs(error));
  }
  const rms = Math.sqrt(squared / samples.length);
  const mean = sum / samples.length;
  // Unshaped TPDF plus nearest rounding has RMS 0.5 LSB and a 1.5 LSB bound.
  assert(peak <= 1.5, `PCM${bits} peak error ${peak} LSB`);
  assert(Math.abs(mean) < 0.02, `PCM${bits} DC error ${mean} LSB`);
  assert(Math.abs(rms - 0.5) < 0.04, `PCM${bits} TPDF RMS error ${rms} LSB`);
  return {
    rmsLsb: round(rms),
    peakLsb: round(peak),
    meanLsb: round(mean),
    rmsDbfs: round(20 * Math.log10(rms / scale)),
  };
}

export function decodedPrecision(samples, reference, path) {
  assert.equal(samples.length, reference.length, path);
  let nonzero = 0,
    off16 = 0,
    off24 = 0,
    power = 0,
    residual = 0;
  for (let i = 0; i < samples.length; i++) {
    const x = samples[i];
    if (x !== 0) {
      nonzero++;
      if (!Number.isInteger(x * 32768)) off16++;
      if (!Number.isInteger(x * 8388608)) off24++;
    }
    power += reference[i] ** 2;
    residual += (x - reference[i]) ** 2;
  }
  // A float file header alone cannot rule out integer rounding in a decoder.
  // Apply these bounds only to the non-silent, moderate-level lossy fixture.
  assert(off16 > nonzero * 0.9, `PCM16 grid in ${path}`);
  assert(off24 > nonzero * 0.25, `PCM24 grid in ${path}`);
  assert(residual < power * 1e-10, `decode residue above -100 dB in ${path}`);
  return { nonzero, off16, off24, signalToDifferenceDb: residual ? round(10 * Math.log10(power / residual)) : null };
}
