import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";
import * as source from "../../src/index.js";

// Exercise the same package entry and import conditions as a fresh evaluator.
// Loading through Vitest here would resolve TS aliases and reuse modules.
const probe = `
  import assert from "node:assert/strict";
  import { registerHooks } from "node:module";
  const root = new URL(".", import.meta.resolve("@oxitone/core")).href;
  const loaded = new Set();
  const hooks = registerHooks({
    load(url, context, next) {
      if (url.startsWith(root)) loaded.add(url);
      return next(url, context);
    },
  });
  const api = await import("@oxitone/core");
  hooks.deregister();
  const project = await import("#project-files");
  const preset = await import("#preset-files");
  assert.equal(api.saveProject, project.saveProject);
  assert.equal(api.loadProject, project.loadProject);
  assert.equal(api.savePreset, preset.savePreset);
  assert.equal(api.loadPreset, preset.loadPreset);

  const song = new api.Project({ name: "First take", seed: 42 });
  const phrase = new api.Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] });
  song.addTrack("Melody").use(song.addChannel()).add(phrase).at({ bar: 1 });
  const snapshot = song.snapshot();
  const restore = () => api.Project.fromSnapshot(snapshot, { assetBaseDir: "." });
  if (process.argv[1] === "browser") {
    for (const operation of [restore, api.loadPreset, api.loadProject])
      assert.throws(operation, { code: "AssetUnavailable" });
  } else {
    assert.deepEqual(restore().snapshot(), snapshot);
  }
  console.log(JSON.stringify({ names: Object.keys(api).sort(), modules: loaded.size }));
`;

it.each(["node", "browser"])("keeps the %s authoring entry small and preserves its file bindings", (condition) => {
  const result = execFileSync(
    process.execPath,
    ["--conditions=" + condition, "--input-type=module", "--eval", probe, condition],
    { cwd: new URL("../../", import.meta.url), encoding: "utf8" },
  );
  const { names, modules } = JSON.parse(result);
  expect(names).toEqual(Object.keys(source).sort());
  // Keep the Core JS read set within one 16-file validation batch per edit.
  expect(modules).toBeGreaterThan(0);
  expect(modules).toBeLessThanOrEqual(16);
});
