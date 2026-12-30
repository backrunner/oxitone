import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, it } from "vitest";
import { beatToWire, pluginUiManifestSchema } from "@oxitone/protocol";
import { createEngine, dispose, getPluginInfo, registerOxp } from "oxitone";
import { openOxp, readOxpDeclarativeUi } from "oxitone/oxp";
import { buildExternalOxpPlugins } from "../src/plugins/build.js";
import { createDrumSong } from "../src/score/song.js";
import { verifyPlugins } from "../src/export/verify.js";

const output = mkdtempSync(join(tmpdir(), "oxitone-drums-"));
let plugins: Awaited<ReturnType<typeof buildExternalOxpPlugins>>;
// Cold compilation and Cargo's shared build lock are preparation, not DSP test time.
beforeAll(async () => {
  plugins = await buildExternalOxpPlugins(output);
}, 600_000);
afterAll(() => {
  rmSync(output, { recursive: true, force: true });
});

it("controls real .oxp plugins through both native and Project/Session APIs", async () => {
  const engine = createEngine({ allowPlugins: "any" });
  try {
    for (const options of plugins) {
      const reg = registerOxp(engine, options);
      expect(getPluginInfo(engine, reg.pluginId, reg.pluginVersion).format).toBe("oxp");
      const pkg = await openOxp(options.path);
      const ui = await readOxpDeclarativeUi(pkg);
      expect(ui).toBeDefined();
      const panel = pluginUiManifestSchema.parse(ui);
      const spec = pkg.manifest.plugin;
      expect([panel.pluginId, panel.pluginVersion]).toEqual([spec.pluginId, spec.pluginVersion]);
      const groups = panel.pages.flatMap((page) => page.groups);
      const bindings = groups.flatMap((group) => {
        expect(group.columns).toBe(group.controls.length);
        return group.controls.map((control) => {
          if (!("parameter" in control)) throw new Error(`Missing binding in ${group.title}`);
          expect(control.label?.length).toBeLessThanOrEqual(9);
          return control.parameter;
        });
      });
      expect(bindings.sort()).toEqual(spec.parameters.map((p) => p.id).sort());
    }
    expect(verifyPlugins(engine, output).diagnostics.every((plugin) => plugin.faults === 0)).toBe(true);
    const project = createDrumSong();
    for (const options of plugins) project.registerOxp(options, { allowPlugins: "any" });
    const render = { end: { beat: beatToWire(4) }, tailSeconds: 0 };
    await project.renderWav({ ...render, path: join(output, "project.wav") });
    const session = await project.compile();
    try {
      await session.renderWav({ ...render, path: join(output, "session.wav") });
      expect(readFileSync(join(output, "project.wav"))).toEqual(readFileSync(join(output, "session.wav")));
      expect(session.pluginDiagnostics().every((plugin) => plugin.faults === 0)).toBe(true);
      project.registeredOxpPlugins[0]!.path = "missing";
      expect(project.registeredOxpPlugins[0]!.path).not.toBe("missing");
      expect(() => project.registerOxp({ ...plugins[0]!, expectedOxpHash: "0".repeat(64) })).toThrow();
    } finally {
      await session.dispose();
    }
  } finally {
    dispose(engine);
  }
}, 120_000);
