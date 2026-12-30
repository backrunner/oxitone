/** Many independent definitions and many uses of a single definition exercise
 * different lookup paths. Both must preserve exact per-clip editing scope. */
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { cpus, platform, release, tmpdir } from "node:os";
import { join } from "node:path";
import { createProject } from "../dist/project-cmd/init.js";
import { ProjectDocument } from "../dist/source/index.js";

const count = 384;
const warmup = 1;
const iterations = 5;
const root = await mkdtemp(join(tmpdir(), "oxitone-placement-bench-"));

function distribution(samples) {
  const sorted = [...samples].sort((a, b) => a - b);
  const percentile = (p) => sorted[Math.ceil(p * sorted.length) - 1];
  return { p50Ms: percentile(0.5), p95Ms: percentile(0.95), p99Ms: percentile(0.99), samples };
}

async function fixture(kind) {
  const folder = join(root, kind);
  await createProject(folder);
  const entry = join(folder, "src/song.ts");
  const starter = await readFile(entry, "utf8");
  const begin = starter.indexOf("const melody =");
  const end = starter.indexOf("project.addTrack");
  assert(begin > 0 && end > begin, "expected the editable starter");
  const phrase = starter.slice(begin, end);
  const code = [starter.slice(0, begin), 'const track = project.addTrack("Melody").use(keys);'];
  if (kind === "shared") code.push(phrase);
  for (let i = 0; i < count; i++) {
    const name = kind === "shared" ? "melody" : "melody" + i;
    if (kind !== "shared") code.push(phrase.replace("const melody =", "const " + name + " ="));
    code.push(`track.add(${name}).at({ bar: ${i + 1} });`);
  }
  await writeFile(entry, [...code, "export default project;"].join("\n"));
  return folder;
}

function verify(document, lastPitch) {
  const { patterns, patternClips } = document.frame.snapshot;
  assert.equal(patternClips.length, count);
  const pitches = new Map(patterns.map((pattern) => [pattern.id, pattern.notes[0].pitch]));
  // Clip identity order in a snapshot need not be chronological.
  const bars = new Set();
  for (const clip of patternClips) {
    const { numerator, denominator } = clip.startBeat;
    const index = numerator / (4 * denominator);
    assert(Number.isInteger(index) && index >= 0 && index < count);
    bars.add(index);
    assert.equal(pitches.get(clip.patternId), index === count - 1 ? lastPitch : 60);
  }
  assert.equal(bars.size, count);
}

async function measure(kind) {
  const entry = await fixture(kind);
  const open = [],
    view = [],
    edit = [];
  for (let i = -warmup; i < iterations; i++) {
    const start = performance.now();
    const document = await ProjectDocument.open({ entry });
    try {
      const accepted = performance.now();
      const state = document.view;
      const projected = performance.now();
      assert.equal(state.status, "ready", state.diagnostic?.message);
      const last = state.arrangementOrder.patternClips.at(-1);
      const sites = state.sites.filter((s) => s.scope === "reference" && s.placements.length === 1);
      assert.equal(sites.length, count);
      assert.equal(new Set(sites.map((s) => s.placements[0])).size, count);
      const target = sites.find((s) => s.placements[0] === last);
      assert.equal(target.references, kind === "shared" ? count : 1);
      const { select, note } = target.outputs[0];
      const before = performance.now();
      await document.edit(state.revision, target.handle, [{ select, expect: note, set: { pitch: 61 } }], last);
      const done = performance.now();
      verify(document, 61);
      if (i >= 0) {
        open.push(accepted - start);
        view.push(projected - accepted);
        edit.push(done - before);
      }
      if (i === iterations - 1) await document.save(document.view.revision);
    } finally {
      document.close();
    }
  }
  const reopened = await ProjectDocument.open({ entry });
  try {
    verify(reopened, 61);
  } finally {
    reopened.close();
  }
  return { kind, open: distribution(open), view: distribution(view), edit: distribution(edit) };
}

try {
  console.log(
    JSON.stringify(
      {
        benchmark: "source-placements",
        cpu: cpus()[0]?.model,
        os: platform() + " " + release(),
        node: process.version,
        count,
        warmup,
        iterations,
        sampleRate: 48000,
        blockSize: 128,
        device: null,
        callbackP95: null,
        callbackP99: null,
        xruns: null,
        cases: [await measure("shared"), await measure("independent")],
      },
      null,
      2,
    ),
  );
} finally {
  await rm(root, { force: true, recursive: true });
}
