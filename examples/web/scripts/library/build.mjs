/** Build one self-contained audition page and preset and audio ZIPs from validated offline renders. */
import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
import {
  listWavetablePresetPackages,
  selectWavetablePresetPackage,
  WAVETABLE_ROLES,
  validatePreset,
} from "../../../../packages/core/dist/index.js";

const output = resolve(import.meta.dirname, "../../../../target/examples");
const stage = await mkdtemp(join(output, ".oxitone-library-"));
const load = (name) => readFile(join(import.meta.dirname, name), "utf8");
const packs = listWavetablePresetPackages();
const zip = (files) => execFileSync("zip", ["-q", "-X", "-", ...files], { cwd: stage, maxBuffer: 8 * 1024 * 1024 });
const mime = (type, bytes) => "data:" + type + ";base64," + bytes.toString("base64");

function waveform(bytes) {
  assert.equal(bytes.toString("ascii", 36, 40), "data");
  assert.equal(bytes.readUInt16LE(20), 3);
  const samples = new Float32Array(bytes.buffer, bytes.byteOffset + 44, (bytes.length - 44) / 4);
  const bins = Array(156).fill(0);
  for (let i = 0; i < samples.length; i++) {
    const b = Math.floor((i * bins.length) / samples.length);
    bins[b] = Math.max(bins[b], Math.abs(samples[i]));
  }
  const max = Math.max(...bins);
  assert(max > 0 && max < 1);
  return bins.map((x) => Math.round(98 * Math.sqrt(x / max)));
}

async function build(pack) {
  const root = join(output, pack.genre ? "genre-bank" : "packages/essentials");
  const entries = JSON.parse(await readFile(join(root, "catalog.json"), "utf8"));
  const selection = selectWavetablePresetPackage(pack.id);
  const sounds = [];
  const manifest = [];
  const files = [];
  const write = async (name, data) => {
    const rel = pack.id + "/" + name;
    await mkdir(join(stage, pack.id), { recursive: true });
    await writeFile(join(stage, rel), data);
    files.push(rel);
  };
  for (const entry of selection.list()) {
    const record = entries.find((row) => row.id === entry.id);
    assert(record && record.packageId === pack.id && record.role === entry.role);
    assert(record.truePeakDbfs <= -4 && record.integratedLufs >= -25 && record.integratedLufs <= -19);
    const path = join(root, pack.genre ?? "essentials", entry.id);
    const file = entry.id + ".oxitonepreset.json";
    const patch = await readFile(path + ".oxitonepreset.json");
    assert.deepEqual(validatePreset(JSON.parse(patch)), selection.channel(entry.id));
    await write(file, patch);
    manifest.push({ ...record, file });
    const wav = await readFile(path + ".wav");
    await writeFile(join(stage, pack.id, entry.id + ".wav"), wav);
    const audio = execFileSync("ffmpeg", [
      "-loglevel",
      "error",
      "-i",
      path + ".wav",
      "-c:a",
      "libmp3lame",
      "-b:a",
      "192k",
      "-f",
      "mp3",
      "pipe:1",
    ]);
    sounds.push({
      ...record,
      file,
      waveform: waveform(wav),
      patch: mime("application/json", patch),
      audio: mime("audio/mpeg", audio),
    });
  }
  await write("manifest.json", JSON.stringify({ ...pack, sounds: manifest }, null, 2) + "\n");
  const bytes = zip(files);
  await writeFile(join(output, pack.id + ".zip"), bytes);
  return { ...pack, sounds, zip: mime("application/zip", bytes) };
}

try {
  const library = [];
  for (const info of packs) library.push(await build(info));
  await writeFile(
    join(output, "Oxitone-Factory.zip"),
    zip(
      packs
        .map((p) => p.id + "/manifest.json")
        .concat(library.flatMap((p) => p.sounds.map((s) => p.id + "/" + s.file))),
    ),
  );
  const data = JSON.stringify({ packs: library, roles: WAVETABLE_ROLES }).replaceAll("<", "\\u003c");
  const script = await load("browser.mjs");
  const html = (await load("library.html"))
    .replace("/* styles */", await load("library.css"))
    .replace("/* browser */", () => script)
    .replace("<!-- library -->", () => data);
  await writeFile(join(output, "Oxitone.html"), html);
  await writeFile(join(stage, "Oxitone.html"), html);
  const archive = "Oxitone-Studio.zip";
  execFileSync("zip", ["-q", "-r", "-X", archive, "Oxitone.html", ...packs.map((p) => p.id)], { cwd: stage });
  await rename(join(stage, archive), join(output, archive));
} finally {
  await rm(stage, { recursive: true, force: true });
}
