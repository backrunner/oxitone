import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { beatToWire, encodeProjectSnapshot } from "@oxitone/protocol";
import {
  compile,
  createEngine,
  dispose,
  exportMidi,
  getPluginDiagnostics,
  getPluginInfo,
  inspectSample,
  registerOxp,
  renderWav,
} from "oxitone";
import { cutup } from "../score/cutup.js";
import { dropPhrases, dropStarts, form } from "../score/form.js";
import { MASTER_LOUDNESS_LUFS } from "../mix/master-chain.js";
import createProject, { dubstep } from "../song.js";
import { outputRoot } from "../paths.js";
import { collectSnapshotPluginIds, horizonOxpRegistrations } from "../plugin.js";
import type { Section } from "../shared.js";
import { inspectSections } from "./verify.js";
import { midiSnapshot } from "./midi-export.js";
import { inspectImpact } from "./impact-analysis.js";

const hashFile = (path: string): string => createHash("sha256").update(readFileSync(path)).digest("hex");

await mkdir(outputRoot, { recursive: true });
const reports = [];
for (const [song, create] of [[dubstep, createProject]] as const) {
  const engine = createEngine({ allowPlugins: "any", loadBuiltins: false });
  try {
    const project = create(),
      snapshot = project.snapshot();
    const registrations = project.registeredOxpPlugins.length
      ? project.registeredOxpPlugins
      : horizonOxpRegistrations();
    const oxpPlugins = registrations.map((registration) => registerOxp(engine, registration));
    for (const id of collectSnapshotPluginIds(snapshot)) {
      const info = getPluginInfo(engine, id, "1.0.0");
      assert.equal(info.format, "oxp", `${id} must execute as standalone .oxp`);
    }
    const plugin = oxpPlugins.find((p) => p.pluginId === "example.drums") ?? oxpPlugins[0]!;
    compile(engine, snapshot);
    const started = performance.now();
    const result = renderWav(engine, snapshot, {
      path: join(outputRoot, `${song.slug}.wav`),
      stems: "none",
      end: { beat: beatToWire(song.bars * 4) },
      tailSeconds: 3,
      bitDepth: 24,
      dither: "tpdf",
    });
    const renderSeconds = (performance.now() - started) / 1000;
    assert.equal(result.files.length, 1, "Expected a single master WAV");
    assert.equal(result.files[0]!.stem, undefined, "Expected the master mix");
    const file = result.files[0]!,
      expectedSeconds = (song.bars * 4 * 60) / song.bpm + 3;
    assert(Math.abs(file.durationSeconds - expectedSeconds) < 0.01, "Incorrect song duration");
    assert(file.truePeakDbfs < -1 && file.peakDbfs > -3, "Unexpected song peak");
    assert(
      Math.abs(file.integratedLufs - MASTER_LOUDNESS_LUFS) < 0.3,
      `Master measured ${file.integratedLufs} LUFS, expected ${MASTER_LOUDNESS_LUFS}`,
    );
    const wav = inspectSample(file.path);
    assert.equal(wav.sampleRate, 48000);
    assert.equal(wav.channels, 2);
    assert(Math.abs(Number(wav.frames) / wav.sampleRate - expectedSeconds) < 0.01);
    const barsPerSecond = song.bpm / 240;
    const tail = inspectSections(
      file.path,
      [
        ["Piano release", song.bars],
        ["Room decay", song.bars + 0.25 * barsPerSecond],
        ["Settled tail", song.bars + 2.75 * barsPerSecond],
      ],
      song.bpm,
      song.bars + 3 * barsPerSecond,
    );
    assert(tail[0]!.rmsDbfs > -75, "The last chord was cut off at the end marker");
    assert(tail[2]!.rmsDbfs < -75, "The last chord is still ringing when the WAV ends");
    const sectionLevels = inspectSections(file.path, song.sections, song.bpm, song.bars);
    assert(
      sectionLevels.every((s) => s.rmsDbfs > -52),
      "Silent arrangement section",
    );
    assert(
      sectionLevels.every((s) => Math.abs(s.dc) < 0.002 && s.stereoCorrelation > 0),
      "DC or stereo cancellation regression",
    );
    // Open sky and Undertow each follow a build. Beyond follows Undertow and must not fall below it.
    for (const index of [2, 5, 6]) {
      const drop = sectionLevels[index]!;
      // A clipped master keeps its kick and snare at this crest. Below it the drop turns into a block.
      assert(drop.crestDb > 9, "Drop transients over-compressed");
      assert(drop.lowSideToMidDb < -20, "Drop bass lost its mono foundation");
      if (index === 6) continue;
      assert(drop.rmsDbfs > sectionLevels[index - 1]!.rmsDbfs + 2, "Build no longer lifts into drop");
      assert(drop.rmsDbfs < sectionLevels[index - 1]!.rmsDbfs + 8, "Build is too quiet relative to drop");
    }
    assert(sectionLevels[6]!.rmsDbfs > sectionLevels[5]!.rmsDbfs - 1, "Final chorus falls over 1 dB behind Drop II");
    assert(sectionLevels[3]!.rmsDbfs < sectionLevels[2]!.rmsDbfs - 5, "Break no longer contrasts with the drop");
    const phrases: Section[] = Array.from({ length: song.bars / 4 }, (_, i) => [`Phrase ${i + 1}`, i * 4]);
    const phraseLevels = inspectSections(file.path, phrases, song.bpm, song.bars);
    for (const phrase of phraseLevels) {
      if (dropPhrases.some(({ start }) => phrase.startBar > start && phrase.startBar <= start + 8)) {
        assert(phrase.crestDb > 8.5, `Flattened drop phrase at bar ${phrase.startBar}`);
      }
    }
    const breakStart = sectionLevels[3]!.startBar;
    const previous = phraseLevels.find((phrase) => phrase.startBar === breakStart - 4)!;
    const landing = phraseLevels.find((phrase) => phrase.startBar === breakStart)!;
    const breakLandingDb = previous.rmsDbfs - landing.rmsDbfs;
    assert(breakLandingDb > 3 && breakLandingDb < 14, "First piano phrase lost its contrast or support after Drop I");
    const impacts = inspectImpact(file.path, song.bpm, dropStarts, (bar) => cutup[bar - form.dropII]?.snares ?? [2]);
    assert(
      impacts.every((i) => i.arrivalLiftDb! > 12),
      "Pre-drop gap no longer clears the downbeat",
    );
    assert(
      impacts.every((i) => i.snareMedianMidLiftDb > 1.5),
      "Snare sustain is buried in the drop mix",
    );
    const diagnostics = getPluginDiagnostics(engine);
    assert.equal(diagnostics.length, oxpPlugins.length, "Every OXP plugin must report diagnostics");
    assert(
      diagnostics.every((d) => d.faults === 0),
      "Native plugin fault",
    );
    const midi = exportMidi(engine, midiSnapshot(snapshot), { path: join(outputRoot, `${song.slug}.mid`) });
    await writeFile(join(outputRoot, `${song.slug}.snapshot.json`), encodeProjectSnapshot(snapshot));
    reports.push({
      ...song,
      ...file,
      sha256: hashFile(file.path),
      renderSeconds,
      realtimeMultiple: expectedSeconds / renderSeconds,
      tracks: snapshot.tracks.length,
      notes: snapshot.patterns.reduce((sum, pattern) => sum + pattern.notes.length, 0),
      loadBuiltins: false,
      sectionLevels,
      phraseLevels,
      tail,
      breakLandingDb,
      impacts,
      midi,
      plugin,
      oxpPlugins,
      diagnostics,
    });
    console.log(
      `${song.title}: ${file.durationSeconds.toFixed(2)} s, ${file.integratedLufs.toFixed(2)} LUFS, ${file.truePeakDbfs.toFixed(2)} dBTP (${oxpPlugins.length} standalone .oxp plugins, loadBuiltins=false)`,
    );
  } finally {
    dispose(engine);
  }
}
await writeFile(
  join(outputRoot, "report.json"),
  `${JSON.stringify(
    {
      sampleRate: 48000,
      blockSize: 128,
      loadBuiltins: false,
      instruments:
        "Standalone OXP 1.0 plugins (Oxitone wavetable, additive, noise, multisampler, drumkit, effects & Circuit drums), public-domain EDM drum one-shots, CC0 crash / CC BY 4.0 Yamaha C3 piano (close and hall microphones) & CC0 orchestral soundpacks",
      songs: reports,
    },
    null,
    2,
  )}\n`,
);
