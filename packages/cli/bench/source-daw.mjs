import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { cpus, platform, release, tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { fileURLToPath } from "node:url";
import { createProject } from "../dist/project-cmd/init.js";
import { ProjectDocument } from "../dist/source/index.js";
import { runtime } from "../dist/runtime.js";

const root = await mkdtemp(join(tmpdir(), "oxitone-daw-benchmark-"));
const iterations = 10,
  warmup = 1,
  measurements = [];
let document,
  step = 0;
function distribution(name, times) {
  assert.equal(times.length, iterations);
  times.sort((a, b) => a - b);
  const percentile = (p) => times[Math.ceil(p * times.length) - 1];
  return { name, p50Ms: percentile(0.5), p95Ms: percentile(0.95), p99Ms: percentile(0.99) };
}
async function measure(name, run, prepare = async () => {}) {
  const times = [];
  for (let i = 0; i < warmup + iterations; i++) {
    await prepare();
    const start = performance.now();
    await run();
    if (i >= warmup) times.push(performance.now() - start);
  }
  measurements.push(distribution(name, times));
}

/** Pair each new project's first edits with a save and fresh evaluation of the same destination. */
async function starterJourney(entry, mark) {
  const start = performance.now();
  await createProject(entry);
  const created = mark("init", start);
  const doc = await ProjectDocument.open({ entry });
  try {
    mark("open", created);
    mark("init-to-accepted", start);
    assert.equal(doc.view.status, "ready", doc.view.diagnostic?.message);
    const song = doc.view.entry;
    const text = () => doc.view.files.find((file) => file.path === song).text;
    const typed = text().replace("pitch: 60", "pitch: 61");
    const code = performance.now();
    await doc.changeCode(doc.view.revision, song, typed);
    mark("code-to-daw", code);
    assert.equal(doc.frame.snapshot.patterns[0].notes[0].pitch, 61);
    const site = doc.view.sites.find((item) => item.scope === "reference" && item.placements.length === 1);
    const { select, note } = site.outputs[0];
    const edit = [{ select, expect: note, set: { ...note, pitch: 62 } }];
    const drag = performance.now();
    await doc.edit(doc.view.revision, site.handle, edit, site.placements[0]);
    mark("daw-to-code", drag);
    assert.equal(text(), typed.replace("pitch: 61", "pitch: 62"));
    const save = performance.now();
    await doc.save(doc.view.revision);
    mark("save", save);
    assert.equal(doc.view.modified, false);
    assert.equal(doc.view.savedRevision, doc.view.revision);
  } finally {
    doc.close();
  }
  const reopen = performance.now();
  const check = await ProjectDocument.open({ entry });
  try {
    mark("reopen", reopen);
    assert.equal(check.view.status, "ready", check.view.diagnostic?.message);
    assert.equal(check.frame.snapshot.patterns[0].notes[0].pitch, 62);
  } finally {
    check.close();
  }
}

async function measureStarters() {
  const samples = new Map();
  for (let i = -warmup; i < iterations; i++) {
    for (const format of ["folder", "archive"]) {
      const path = join(root, "新歌 " + i + (format === "archive" ? ".oxi" : ""));
      await starterJourney(path, (step, start) => {
        const end = performance.now();
        if (i >= 0) {
          const key = format + "-" + step;
          if (!samples.has(key)) samples.set(key, []);
          samples.get(key).push(end - start);
        }
        return end;
      });
    }
  }
  return {
    scope: "In-process document acceptance, excluding app startup, UI and editor debounce",
    notes: 4,
    placements: 1,
    measurements: Array.from(samples, ([name, times]) => distribution(name, times)),
  };
}

async function edit() {
  const view = document.view,
    site = view.sites.find((site) => site.scope === "definition" && site.label === "phrase");
  await document.edit(view.revision, site.handle, [
    { select: { iteration: 2, note: { step: 1 } }, set: { pitch: 65 + (++step % 2) } },
  ]);
}
try {
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(fileURLToPath(new URL("../../core", import.meta.url)), join(root, "node_modules/@oxitone/core"), "dir");
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    "import { Project, chord, arp, wavetable, effect } from '@oxitone/core'; const phrase = arp(chord(60, 'major'), 'upDown', 0.25).repeat(25); const project = new Project({ sampleRate: 48000, blockSize: 128 }); const voice = wavetable(); const rack = [effect('delay'), effect('delay', { feedback: .6 })]; const channel = project.addChannel({ instrument: voice, effectChain: rack }); project.addTrack('First').use(channel).pattern(phrase).at({ bar: 1 }); project.addTrack('Second').use(channel).pattern(phrase).at({ bar: 2 }); export default project;",
  );
  document = await ProjectDocument.open({ entry });
  if (document.view.status !== "ready") throw new Error(JSON.stringify(document.view.diagnostic));
  await measure("whole-project-edit-validate-accept", edit);
  await measure("configuration-edit-validate-accept", async () => {
    const view = document.view,
      site = view.configurationSites.find((site) => site.scope === "reference" && site.label === "instrument");
    await document.editConfiguration(
      view.revision,
      site.handle,
      { kind: "parameters", values: { level: 0.3 + (++step % 2) / 10 } },
      site.usages[0].handle,
    );
  });
  await measure("rack-review-validate", async () => {
    const view = document.view,
      site = view.rackSites.find((site) => site.scope === "reference" && site.label === "effectChain");
    await document.planMaterializeRack(view.revision, site.handle, site.usages[0].owner);
    document.cancelMaterialize(view.revision, document.view.rackMaterialization.planId);
  });
  await measure("dirty-journal-save", () => document.save(document.view.revision), edit);
  await measure("effect-order-validate-accept", async () => {
    const view = document.view,
      channel = document.frame.snapshot.channels[0];
    const site = view.effectOwnerSites.find((site) => site.scope === "definition" && site.owner === channel.id);
    await document.editEffectOrder(
      view.revision,
      site.handle,
      channel.id,
      channel.effectChain.map((effect) => effect.instanceId).reverse(),
    );
  });
  await measure("source-and-plugin-projection", () => {
    JSON.stringify(document.view);
    JSON.stringify(document.frame);
  });
  await measure("mixer-configure-validate-accept", () =>
    document.configure(document.view.revision, {
      kind: "channel",
      index: 0,
      values: { level: 0.6 + (++step % 2) / 10 },
    }),
  );
  await measure("playlist-resize-validate-accept", () =>
    document.arrange(document.view.revision, {
      action: "resize",
      kind: "pattern",
      resource: 0,
      clip: 0,
      durationBeats: 80 + (++step % 2) * 4,
    }),
  );
  await measure("fresh-project-reopen", async () => {
    const reopened = await ProjectDocument.open({ entry });
    try {
      if (reopened.view.status !== "ready") throw new Error(JSON.stringify(reopened.view.diagnostic));
    } finally {
      reopened.close();
    }
  });
  console.log(
    JSON.stringify(
      {
        benchmark: "source-daw",
        cpu: cpus()[0]?.model,
        os: `${platform()} ${release()}`,
        runtime,
        runtimeVersion: process.versions[runtime],
        node: process.version,
        notes: 100,
        placements: 2,
        plugins: document.view.plugins.length,
        iterations,
        warmup,
        sampleRate: 48000,
        blockSize: 128,
        device: null,
        callbackP95: null,
        callbackP99: null,
        xruns: null,
        measurements,
        starter: process.argv.includes("--starter") ? await measureStarters() : undefined,
      },
      null,
      2,
    ),
  );
} finally {
  document?.close();
  await rm(root, { recursive: true, force: true });
}
