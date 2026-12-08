import { createHash } from "node:crypto";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { Pattern, Project, multisampler } from "@oxitone/core";
import { drumkitStateSchema, drumPadRoles, ErrorCode, multisamplerStateSchema } from "@oxitone/protocol";
import {
  SOUNDPACK_IDS,
  addSoundpackChannel,
  bass,
  brass,
  getSoundpackManifest,
  guitar,
  harp,
  keys,
  mallet,
  percussion,
  piano,
  plucked,
  soundpackEffects,
  soundpackInstrument,
  strings,
  synth,
  woodwind,
} from "../src/index.js";

const tempDirs: string[] = [];

async function makeTempDir(prefix: string): Promise<string> {
  const dir = await mkdtemp(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

function makeHarmonicWav(sampleRate = 48000, durationSeconds = 0.25, hz = 220): Buffer {
  const frames = Math.floor(sampleRate * durationSeconds);
  const channels = 2;
  const dataSize = frames * channels * 2;
  const buf = Buffer.alloc(44 + dataSize);
  buf.write("RIFF", 0, "ascii");
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write("WAVEfmt ", 8, "ascii");
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(channels, 22);
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * channels * 2, 28);
  buf.writeUInt16LE(channels * 2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write("data", 36, "ascii");
  buf.writeUInt32LE(dataSize, 40);
  for (let i = 0; i < frames; i++) {
    const t = i / sampleRate;
    const env = Math.exp(-t * 4);
    let s = 0;
    for (let h = 1; h <= 12; h++) {
      s += Math.sin(2 * Math.PI * hz * h * t) / h;
    }
    const sample = Math.max(-1, Math.min(1, s * 0.28 * env));
    const int16 = Math.round(sample * 32767);
    const off = 44 + i * 4;
    buf.writeInt16LE(int16, off);
    buf.writeInt16LE(int16, off + 2);
  }
  return buf;
}

function wavBrightness(wav: Buffer): number {
  let offset = 12;
  let data: Buffer | undefined;
  while (offset + 8 <= wav.length) {
    const id = wav.toString("ascii", offset, offset + 4);
    const size = wav.readUInt32LE(offset + 4);
    if (id === "data") {
      data = wav.subarray(offset + 8, offset + 8 + size);
      break;
    }
    offset += 8 + size + (size & 1);
  }
  if (!data) throw new Error("rendered WAV missing data chunk");
  let sumSq = 0;
  let diffSq = 0;
  let count = 0;
  let prev = 0;
  for (let i = 0; i + 8 <= data.length; i += 8) {
    const sample = data.readFloatLE(i);
    sumSq += sample * sample;
    if (count > 0) {
      const diff = sample - prev;
      diffSq += diff * diff;
    }
    prev = sample;
    count++;
  }
  return Math.sqrt(diffSq / Math.max(1, count - 1)) / Math.sqrt(sumSq / Math.max(1, count));
}

afterEach(async () => {
  while (tempDirs.length > 0) {
    await rm(tempDirs.pop()!, { recursive: true, force: true });
  }
});

describe("soundpack instrument builders and channel voicings", () => {
  it("builds valid instrument refs and channels for every soundpack and deduplicates shared samples", () => {
    const project = new Project({ name: "Roster", seed: 1 });
    const roleSet = new Set<string>(drumPadRoles);
    for (const id of SOUNDPACK_IDS) {
      const manifest = getSoundpackManifest(id);
      const ch = addSoundpackChannel(project, id, { cacheDir: "/tmp/oxitone-sp-mock" });
      expect(ch.effectChain.length).toBeGreaterThanOrEqual(2);
      if (manifest.engine === "drumkit") {
        expect(ch.instrument.pluginId).toBe("oxitone.drumkit");
        const state = drumkitStateSchema.parse(ch.instrument.state);
        expect(state.regions.length).toBeGreaterThan(0);
        expect(state.regions.length).toBeLessThanOrEqual(256);
        for (const region of state.regions) {
          expect(roleSet.has(region.role)).toBe(true);
          expect(region.pan).toBeGreaterThanOrEqual(-1);
          expect(region.pan).toBeLessThanOrEqual(1);
          expect(region.tuneSemitones).toBeGreaterThanOrEqual(-24);
          expect(region.tuneSemitones).toBeLessThanOrEqual(24);
          expect(region.chokeGroup).toBeGreaterThanOrEqual(0);
        }
      } else {
        expect(ch.instrument.pluginId).toBe("oxitone.multisampler");
        const state = multisamplerStateSchema.parse(ch.instrument.state);
        expect(state.regions.length).toBeGreaterThan(0);
        expect(state.regions.length).toBeLessThanOrEqual(256);
      }
    }

    const dedup = new Project({ name: "Dedup", seed: 2 });
    const soft = soundpackInstrument(dedup, "una-corda-soft", { cacheDir: "/tmp/sp", keyRange: [60, 65] });
    const countAfterSoft = dedup.samples.length;
    const felt = soundpackInstrument(dedup, "felt-piano", { cacheDir: "/tmp/sp", keyRange: [60, 65] });
    expect(dedup.samples.length).toBe(countAfterSoft);
    expect(soft.resources).toEqual(felt.resources);

    expect(piano(dedup, "pop", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "edm", { keyRange: [60, 65] }).resources).toEqual(
      piano(dedup, "pop-grand", { keyRange: [60, 65] }).resources,
    );
    expect(piano(dedup, "hall", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "kawai", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "cp80", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "rhodes", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "wurli", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "pianet", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "tx81z", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "upright", { keyRange: [60, 65] }).pluginId).toBe("oxitone.multisampler");
    expect(piano(dedup, "felt", { keyRange: [60, 65] }).parameters.start).toBe(0.018);
    expect(strings(dedup, "violin-sustain").pluginId).toBe("oxitone.multisampler");
    expect(strings(dedup, "solo-violin").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "flute").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "saxophone").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "soprano-sax").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "alto-sax").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "baritone-sax").pluginId).toBe("oxitone.multisampler");
    expect(woodwind(dedup, "harmonica").pluginId).toBe("oxitone.multisampler");
    expect(brass(dedup, "trumpet").pluginId).toBe("oxitone.multisampler");
    expect(brass(dedup, "trombone").pluginId).toBe("oxitone.multisampler");
    expect(guitar(dedup, "classical").pluginId).toBe("oxitone.multisampler");
    expect(guitar(dedup, "clean").pluginId).toBe("oxitone.multisampler");
    expect(guitar(dedup, "overdrive").pluginId).toBe("oxitone.multisampler");
    expect(guitar(dedup, "distortion").pluginId).toBe("oxitone.multisampler");
    expect(guitar(dedup, "steel").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "finger").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "lately").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "jazz").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "growl").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "eub").pluginId).toBe("oxitone.multisampler");
    expect(bass(dedup, "contrabass-sustain").pluginId).toBe("oxitone.multisampler");
    expect(plucked(dedup, "ukulele").pluginId).toBe("oxitone.multisampler");
    expect(plucked(dedup, "dan-tranh").pluginId).toBe("oxitone.multisampler");
    expect(keys(dedup, "pipe-organ").pluginId).toBe("oxitone.multisampler");
    expect(keys(dedup, "accordion").parameters.transpose).toBe(-0.25);
    expect(keys(dedup, "clavinet").pluginId).toBe("oxitone.multisampler");
    expect(keys(dedup, "celesta").pluginId).toBe("oxitone.multisampler");
    expect(mallet(dedup, "vibraphone").pluginId).toBe("oxitone.multisampler");
    expect(mallet(dedup, "handpan").pluginId).toBe("oxitone.multisampler");
    expect(mallet(dedup, "balafon").pluginId).toBe("oxitone.multisampler");
    expect(mallet(dedup, "wine-glasses").pluginId).toBe("oxitone.multisampler");
    expect(synth(dedup, "analog-brass").pluginId).toBe("oxitone.multisampler");
    expect(synth(dedup, "string-machine").pluginId).toBe("oxitone.multisampler");
    expect(synth(dedup, "choir").pluginId).toBe("oxitone.multisampler");
    expect(synth(dedup, "pad").pluginId).toBe("oxitone.multisampler");
    expect(percussion(dedup, "timpani").pluginId).toBe("oxitone.multisampler");
    expect(harp(dedup).pluginId).toBe("oxitone.multisampler");

    // Calibrated preprocessing, fine tuning, looping, and mono-compatible effect widths.
    const xyloState = multisamplerStateSchema.parse(mallet(dedup, "xylophone").state);
    expect(xyloState.regions.every((r) => (r.tuneCents ?? 0) < 0)).toBe(true);
    const latelyRef = bass(dedup, "lately");
    expect(latelyRef.parameters.loop).toBe(1);
    const tubaProj = new Project({ name: "TubaEdits", seed: 4 });
    soundpackInstrument(tubaProj, "tuba", { cacheDir: "/tmp/sp" });
    const tubaTrimmed = tubaProj.samples.find((s) => s.assetUri.endsWith("Tuba3_sus_A#1_v1_rr1_Mid.wav"));
    expect(tubaTrimmed?.edits?.endFrame).toBe("396900");
    expect(tubaTrimmed?.edits?.fadeOut?.lengthFrames).toBe("3528");
    const wurliProj = new Project({ name: "WurliEdits", seed: 5 });
    soundpackInstrument(wurliProj, "wurlitzer-ep200", { cacheDir: "/tmp/sp" });
    expect(wurliProj.samples.every((s) => s.edits?.fadeOut !== undefined)).toBe(true);
    expect(wurliProj.samples.some((s) => s.edits?.declip === true)).toBe(true);
    for (const id of SOUNDPACK_IDS) {
      for (const fx of soundpackEffects(id)) {
        if (fx.pluginId === "oxitone.reverb" || fx.pluginId === "oxitone.chorus") {
          expect(fx.parameters.width ?? 1).toBeLessThanOrEqual(1);
        }
      }
    }
  });

  it("rejects invalid arguments before mutating project revision or registering samples", async () => {
    const project = new Project({ name: "Atomic", seed: 3 });
    const rev0 = project.revision;
    expect(() => soundpackInstrument(project, "felt-piano", { keyRange: [80, 60] })).toThrowError();
    expect(() => soundpackInstrument(project, "felt-piano", { level: Number.NaN })).toThrowError();
    expect(() => soundpackInstrument(project, "flute", { keyRange: [21, 30] })).toThrowError();
    expect(() => addSoundpackChannel(project, "felt-piano", { level: 9 })).toThrowError();
    expect(() => addSoundpackChannel(project, "felt-piano", { mixerChannelId: "mix_missing" })).toThrowError();
    expect(project.revision).toBe(rev0);
    expect(project.samples).toHaveLength(0);

    const emptyCache = await makeTempDir("oxitone-sp-missing-");
    expect(() => soundpackInstrument(project, "felt-piano", { cacheDir: emptyCache, verifyOnDisk: true })).toThrowError(
      expect.objectContaining({ code: ErrorCode.AssetUnavailable }),
    );
    expect(project.revision).toBe(rev0);
  });

  it("renders offline WAVs through Rust with measurably warmer felt voicing than grand", async () => {
    const dir = await makeTempDir("oxitone-sp-render-");
    const wavPath = join(dir, "tone.wav");
    const wavBytes = makeHarmonicWav(48000, 0.3, 880);
    await mkdir(dir, { recursive: true });
    await writeFile(wavPath, wavBytes);
    const sha256 = createHash("sha256").update(wavBytes).digest("hex");

    const renderWith = async (
      id: "steinway-grand" | "pop-grand" | "kawai-grand" | "cp80-electric-grand" | "felt-piano",
    ) => {
      const project = new Project({ name: id, seed: 11 });
      const sample = project.addSample({
        assetUri: wavPath,
        sha256,
        format: "wav",
        sampleRate: 48000,
        channels: 2,
        frames: BigInt((wavBytes.length - 44) / 4),
      });
      const ch = project.addChannel({
        instrument: multisampler([{ sample, rootKey: 81, keyRange: [0, 127], velocityRange: [1, 127], gain: 1 }], {
          amp: { attack: id === "felt-piano" ? 0.012 : 0.004, release: 0.4 },
        }),
        effectChain: soundpackEffects(id),
      });
      project
        .addTrack(id)
        .use(ch)
        .add(new Pattern({ lengthBeats: 1, notes: [{ pitch: 81, start: 0, duration: 0.5, velocity: 0.8 }] }))
        .at({ bar: 1 });
      const outPath = join(dir, `${id}.wav`);
      const report = await project.renderWav({ path: outPath, end: { seconds: 0.4 }, tailSeconds: 0 });
      const buf = await (await import("node:fs/promises")).readFile(outPath);
      return { report, brightness: wavBrightness(buf) };
    };

    const grand = await renderWith("steinway-grand");
    const pop = await renderWith("pop-grand");
    const kawai = await renderWith("kawai-grand");
    const cp80 = await renderWith("cp80-electric-grand");
    const felt = await renderWith("felt-piano");
    expect(grand.report.files[0]!.peakDbfs).toBeGreaterThan(-40);
    expect(pop.report.files[0]!.peakDbfs).toBeGreaterThan(-40);
    expect(kawai.report.files[0]!.peakDbfs).toBeGreaterThan(-40);
    expect(cp80.report.files[0]!.peakDbfs).toBeGreaterThan(-40);
    expect(felt.report.files[0]!.peakDbfs).toBeGreaterThan(-45);
    expect(felt.brightness).toBeLessThan(grand.brightness);
    expect(pop.brightness).toBeGreaterThan(grand.brightness);
    expect(kawai.brightness).toBeGreaterThan(grand.brightness);
    expect(cp80.brightness).toBeGreaterThan(felt.brightness);
  });
});
