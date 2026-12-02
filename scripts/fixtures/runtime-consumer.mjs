// Copied into a temporary consumer project with local npm packages by smoke-runtimes.mjs.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { readFile, rename, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { setTimeout } from "node:timers/promises";
import { createEngine, dispose, getProtocolVersion, inspectSample, Project } from "oxitone";
import { scanVst3Bundles } from "oxitone/vst3";
import { exportMidi } from "@oxitone/midi";
import { SOUNDPACK_IDS, listSoundpacks } from "@oxitone/soundpacks";
import { WasmEngine } from "@oxitone/web";
import { ProjectDocument } from "@oxitone/cli/source";

const [expected, runnerUrl] = process.argv.slice(2);
const runtime = process.versions.bun ? "bun" : process.versions.deno ? "deno" : "node";
assert.equal(runtime, expected);
const { PreviewRunner } = await import(runnerUrl);
let preview;
let project;
try {
  const frame = new Promise((accept, reject) => {
    preview = new PreviewRunner(
      resolve("project.mjs"),
      (frame) => {
        if (frame.type === "snapshot") accept(frame);
        if (frame.type === "diagnostic") reject(new Error(frame.message));
      },
      { watch: false },
    );
  });
  await preview.start();
  project = Project.fromSnapshot((await frame).snapshot);
  assert.equal(project.snapshot().name, "Runtime phrase");
} finally {
  await preview?.close();
}
const engine = createEngine({ audioBackend: "simulated" });
try {
  assert.equal(engine.protocolVersion, getProtocolVersion());
} finally {
  dispose(engine);
}
await project.save("saved");
const restored = await Project.load("saved");
const report = await restored.renderWav({ path: "sdk.wav", tailSeconds: 0 });
assert.ok(report.files[0].peakDbfs > -60);
assert.equal(inspectSample(resolve("sdk.wav")).channels, 2);
exportMidi(restored, { path: "sdk.mid" });
assert.deepEqual(await scanVst3Bundles({ directories: [] }), []);
assert.equal(SOUNDPACK_IDS.length, 49);
assert.equal(listSoundpacks({ cacheDir: resolve("nonexistent-soundpacks") }).length, 49);
const wasm = await WasmEngine.create(await readFile(new URL(import.meta.resolve("@oxitone/web/oxitone.wasm"))));
try {
  wasm.compile(restored);
  assert.deepEqual(Buffer.from(wasm.exportMidi()), await readFile("sdk.mid"));
} finally {
  wasm.dispose();
}

const entry = resolve("song.ts");
const document = await ProjectDocument.open({ entry });
let stopWatching;
try {
  assert.equal(document.view.status, "ready", document.view.diagnostic?.message);
  assert.equal(document.frame.snapshot.name, "Runtime phrase");
  const dependency = resolve("node_modules/voice-settings/settings.json");
  for (const path of [
    "node_modules/voice/pitch.ts",
    "node_modules/voice-settings/index.cjs",
    "bun.lock",
    "deno.json",
    "deno.lock",
    dependency,
  ]) {
    assert.ok(document.dependencyPaths.includes(resolve(path)), `${path} missing from evaluation read set`);
  }
  const edit = () => document.configure(document.view.revision, { kind: "channel", index: 0, values: { level: 0.4 } });
  await writeFile(dependency, '{"pitch":66}');
  await assert.rejects(edit, { code: "SourceChanged" });
  await document.synchronizeDisk();
  await edit();
  await document.save(document.view.revision);
  const saved = await readFile(entry, "utf8");
  assert.match(saved, /\.configure\(/);
  const { watchProjectDocument } = await import(new URL("../source/document/document-watch.js", runnerUrl));
  let watchError;
  stopWatching = watchProjectDocument(document, entry, (error) => (watchError = error));
  for (const name of ["First atomic save", "Second atomic save"]) {
    await writeFile(entry + ".tmp", saved.replace("Runtime phrase", name));
    await rename(entry + ".tmp", entry);
    const deadline = Date.now() + 10_000;
    while (document.frame?.snapshot?.name !== name) {
      if (watchError) throw watchError;
      assert.ok(Date.now() < deadline, `Atomic save was not reloaded: ${document.view.diagnostic?.message ?? entry}`);
      await setTimeout(25);
    }
  }
  stopWatching();
  stopWatching = undefined;
  const invalid = await document.changeCode(document.view.revision, entry, saved + '\nthrow Error("worker failed");');
  assert.equal(invalid.status, "invalid");
  assert.match(invalid.diagnostic.message, /worker failed/);
  const waiting = document.changeCode(
    document.view.revision,
    entry,
    saved + '\n(await import("node:fs")).writeFileSync("entered", "1"); await new Promise(r => setTimeout(r, 30000));',
  );
  const cancelled = assert.rejects(waiting, { code: "SourceChanged" });
  const deadline = Date.now() + 8_000;
  while (!existsSync("entered")) {
    assert.ok(Date.now() < deadline, "Evaluation did not reach the cancellation barrier");
    await setTimeout(25);
  }
  document.close();
  await cancelled;
} finally {
  stopWatching?.();
  if (document.view.status !== "closed") document.close();
}
console.log(`${runtime} ${process.versions[runtime]} passed`);
