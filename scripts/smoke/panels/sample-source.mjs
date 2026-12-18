/** Original one-second mono examples. The gallery never needs a sample library or a device. */
import { createHash } from "node:crypto";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";

const rate = 48000;
const tau = 2 * Math.PI;

export async function writeSample(root, file, signal) {
  const wav = Buffer.alloc(44 + rate * 2);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate * 2, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(rate * 2, 40);
  for (let i = 0; i < rate; i++) {
    const value = Math.max(-1, Math.min(1, signal(i / rate)));
    wav.writeInt16LE(Math.round(32767 * value), 44 + i * 2);
  }
  await writeFile(join(root, file), wav);
  return createHash("sha256").update(wav).digest("hex");
}

function noiseSource(seed) {
  let value = seed;
  return () => {
    value = (Math.imul(value, 1664525) + 1013904223) >>> 0;
    return value / 2147483648 - 1;
  };
}

function tine(pitch, edge) {
  const frequency = 440 * 2 ** ((pitch - 69) / 12);
  return (t) => {
    const phase = tau * frequency * t;
    const body = 0.65 * Math.sin(phase) * Math.exp(-4.5 * t);
    const attack = Math.sin(phase * 4.01) + Math.sin(phase * 6.97) / 3;
    return Math.min(t * 500, 1, (1 - t) * 25) * (body + edge * attack * Math.exp(-14 * t));
  };
}

function room() {
  const noise = noiseSource(193);
  const early = new Map([
    [0, 0.75],
    [613, 0.21],
    [970, -0.14],
    [1497, 0.12],
    [2198, -0.08],
  ]);
  return (t) => {
    const wet = t < 0.017 ? 0 : 0.016 * noise() * Math.exp(-7.2 * t);
    return (early.get(Math.round(rate * t)) ?? 0) + wet;
  };
}

function kit() {
  const random = noiseSource(9701);
  const hit = (t, hz, fall) => Math.sin(tau * (hz * t + 2.2 * (1 - Math.exp(-55 * t)))) * Math.exp(-fall * t);
  const ring = (t, base) => Math.sin(tau * base * t) * Math.sin(tau * 5431 * t);
  const hat = (t, fade) => (0.31 * ring(t, 8221) + 0.11 * random()) * Math.exp(-t * fade);
  return {
    kick: (t) => 0.85 * hit(t, 53, 9),
    rim: (t) => 0.56 * hit(t, 744, 130) + 0.3 * hit(t, 410, 56),
    snare: (t) => 0.45 * hit(t, 180, 28) + 0.45 * random() * Math.exp(-20 * t),
    tom: (t) => 0.69 * hit(t, 110, 12),
    closed: (t) => hat(t, 57),
    openHat: (t) => hat(t, 12),
    crash: (t) => hat(t, 6) + 0.18 * ring(t, 6013) * Math.exp(-8 * t),
  };
}

function slices() {
  const { kick, rim, snare, tom, closed, openHat } = kit();
  // A hard slice boundary always lands on silence.
  const sounds = [kick, closed, rim, closed, snare, tom, openHat, closed];
  return (t) => {
    const index = Math.floor(t * 8);
    const time = t - index / 8;
    return sounds[index](time) * Math.min(1, time * 4000, (0.125 - time) * 240);
  };
}

export async function exampleSamples(root, id) {
  const voices = {
    sampler: () => ({ cobalt: tine(60, 0.19) }),
    multisampler: () => ({ soft: tine(48, 0.03), hard: tine(60, 0.24), glass: tine(72, 0.16) }),
    convolver: () => ({ room: room() }),
    drumkit: kit,
    slicer: () => ({ pocket: slices() }),
  };
  if (!Object.hasOwn(voices, id)) return "";
  const lines = [];
  for (const [key, signal] of Object.entries(voices[id]())) {
    const file = key + ".wav";
    const sha = await writeSample(root, file, signal);
    lines.push(`const ${key} = project.addSample({
  assetUri: "./${file}",
  sha256: "${sha}",
  format: "wav", sampleRate: 48000, channels: 1, frames: 48000n,
});`);
  }
  return lines.join("\n") + "\n";
}
