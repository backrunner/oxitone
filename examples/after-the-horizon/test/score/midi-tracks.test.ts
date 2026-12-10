import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, it } from "vitest";
import { compile, createEngine, dispose, exportMidi, getPluginInfo, registerOxp } from "oxitone";
import { openOxp, readOxpDeclarativeUi } from "oxitone/oxp";
import { pluginUiManifestSchema, projectSnapshotSchema } from "@oxitone/protocol";
import { midiSnapshot } from "../../src/export/midi-export.js";
import { buildCircuitDrumOxp, drumPanel } from "../../src/plugin.js";
import { createDubstepSong } from "../../src/song.js";
import { fixtureSongAssets } from "../helpers/piano-fixture.js";

const output = mkdtempSync(join(tmpdir(), "oxitone-horizon-"));
let drums: Awaited<ReturnType<typeof buildCircuitDrumOxp>>;

beforeAll(async () => {
  drums = await buildCircuitDrumOxp(output);
}, 600_000);

afterAll(() => {
  rmSync(output, { recursive: true, force: true });
});

it("compiles more than 16 audio tracks with .oxp drums without MIDI assignments and checks the limit only on export", async () => {
  const engine = createEngine({ allowPlugins: "any" });
  try {
    const reg = registerOxp(engine, drums);
    expect(getPluginInfo(engine, reg.pluginId, reg.pluginVersion).format).toBe("oxp");
    const pkg = await openOxp(drums.path);
    const ui = await readOxpDeclarativeUi(pkg);
    expect(() => pluginUiManifestSchema.parse(ui)).not.toThrow();
    const project = createDubstepSong(fixtureSongAssets(output));
    project.registerOxp(drums, { allowPlugins: "any" });
    project.registerPluginUi(drumPanel);
    expect(() => pluginUiManifestSchema.parse(drumPanel)).not.toThrow();
    const snapshot = projectSnapshotSchema.parse(project.snapshot());
    expect(snapshot.tracks.length).toBeGreaterThan(16);
    expect(snapshot.tracks.every((t) => t.midiChannel === undefined)).toBe(true);
    expect(() => compile(engine, snapshot)).not.toThrow();
    expect(() => exportMidi(engine, snapshot, {})).toThrowError(expect.objectContaining({ code: "MidiChannelLimit" }));
    expect(exportMidi(engine, midiSnapshot(snapshot), {}).bytesBase64).toBeTruthy();
    expect(() => compile(engine, snapshot)).not.toThrow();
  } finally {
    dispose(engine);
  }
}, 30_000);
