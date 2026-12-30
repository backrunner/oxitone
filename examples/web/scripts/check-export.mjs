import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Project, WasmEngine } from "@oxitone/web";

// Before Play, the page must export the project's clock without an AudioContext.
export async function checkExport(page) {
  const engine = await WasmEngine.create(await readFile(new URL(import.meta.resolve("@oxitone/web/oxitone.wasm"))));
  const song = "**/songs/after-the-horizon.snapshot.json";
  const assets = "**/assets/*";
  try {
    engine.compile(new Project({ sampleRate: 44_100 }));
    const bytes = Buffer.from(engine.renderWav({ frames: 4410 }));
    for (let i = 0; i < 4410; i++) {
      const phase = (2 * Math.PI * i) / 44_100;
      bytes.writeFloatLE(0.25 * Math.sin(20_000 * phase), 44 + i * 8);
      bytes.writeFloatLE(0.25 * Math.sin(21_500 * phase), 48 + i * 8);
    }
    const info = engine.importSample(bytes, "wav");
    const project = new Project({ sampleRate: 48_000, seed: 142 });
    const sample = project.addSample({ ...info, frames: BigInt(info.frames), assetUri: "probe.wav" });
    project.addTrack().use(project.addChannel()).sample(sample).at({ bar: 1 });
    const snapshot = project.snapshot();
    const frames = Number(engine.compile(snapshot).contentEndFrame);
    await page.route(song, (route) => route.fulfill({ json: snapshot }));
    await page.route(assets, (route) => route.fulfill({ body: bytes, contentType: "audio/wav" }));
    await page.selectOption("#song", "after-the-horizon");
    const selector = page.getByLabel("Resampling");
    assert.equal(await selector.inputValue(), "256-sinc");
    const defaults = engine.renderWav({ frames, bitDepth: 24 });
    const tiers = ["256-sinc", "64-sinc", "512-sinc"];
    for (const resampleQuality of [...tiers, "256-sinc"]) {
      if ((await selector.inputValue()) !== resampleQuality) await selector.selectOption(resampleQuality);
      const [download] = await Promise.all([page.waitForEvent("download"), page.click("#export")]);
      const actual = await readFile(await download.path());
      await download.delete();
      assert.equal(actual.readUInt32LE(24), 48_000);
      assert.equal(actual.readUInt16LE(34), 24);
      const expected = engine.renderWav({ frames, bitDepth: 24, resampleQuality });
      assert(actual.equals(expected), `Downloaded WAV differs at ${resampleQuality}`);
      if (resampleQuality === "256-sinc") assert(actual.equals(defaults));
    }
    assert.deepEqual(await page.evaluate(() => window.oxitoneTestAudioSinks), []);
    await page.selectOption("#song", "glass");
    return { frames, tiers, bitDepth: 24, sampleRate: 48_000 };
  } finally {
    engine.dispose();
    await page.unroute(assets);
    await page.unroute(song);
  }
}
