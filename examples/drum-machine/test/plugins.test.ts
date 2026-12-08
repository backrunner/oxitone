import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, it } from "vitest";
import { beatToWire } from "@oxitone/protocol";
import { createEngine, dispose, registerPlugin } from "oxitone";
import { buildPlugins } from "../src/plugins/build.js";
import { createDrumSong } from "../src/score/song.js";
import { verifyPlugins } from "../src/export/verify.js";

const output = mkdtempSync(join(tmpdir(), "oxitone-drums-"));
let plugins: Awaited<ReturnType<typeof buildPlugins>>;
// Cold compilation and Cargo's shared build lock are preparation, not DSP test time.
beforeAll(async () => {
  plugins = await buildPlugins(output);
}, 600_000);
afterAll(() => {
  rmSync(output, { recursive: true, force: true });
});

it("controls real dynamic plugins through both native and Project/Session APIs", async () => {
  const engine = createEngine({ allowPlugins: "any" });
  try {
    for (const options of plugins) registerPlugin(engine, options);
    expect(verifyPlugins(engine, output).diagnostics.every((plugin) => plugin.faults === 0)).toBe(true);
    const project = createDrumSong();
    for (const options of plugins) project.registerPlugin(options, { allowPlugins: "any" });
    const render = { end: { beat: beatToWire(4) }, tailSeconds: 0 };
    await project.renderWav({ ...render, path: join(output, "project.wav") });
    const session = await project.compile();
    try {
      await session.renderWav({ ...render, path: join(output, "session.wav") });
      expect(readFileSync(join(output, "project.wav"))).toEqual(readFileSync(join(output, "session.wav")));
      expect(session.pluginDiagnostics().every((plugin) => plugin.faults === 0)).toBe(true);
      project.registeredPlugins[0]!.libraryPath = "missing";
      expect(project.registeredPlugins[0]!.libraryPath).not.toBe("missing");
      expect(() => project.registerPlugin({ ...plugins[0]!, expectedHash: "0".repeat(64) })).toThrow();
    } finally {
      await session.dispose();
    }
  } finally {
    dispose(engine);
  }
}, 120_000);
