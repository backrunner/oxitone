import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { prepareSongAssets } from "../instruments/acoustic-assets.js";
import { outputRoot } from "../paths.js";
import { buildCircuitDrumPlugin } from "../plugin.js";

const plugins = join(outputRoot, "plugins");
await mkdir(plugins, { recursive: true });
const drums = await buildCircuitDrumPlugin();
const bytes = await readFile(drums.libraryPath);
const expectedHash = createHash("sha256").update(bytes).digest("hex");
if (expectedHash !== drums.expectedHash) throw new Error("Circuit changed during preparation");
const libraryPath = join(plugins, `circuit-${expectedHash}${extname(drums.libraryPath)}`);
const temporary = join(plugins, `.prepare-${randomUUID()}`);
try {
  // The preview can outlive a rebuild of Cargo's shared release artifact.
  await writeFile(temporary, bytes, { mode: 0o755 });
  await rename(temporary, libraryPath);
  await prepareSongAssets();
  await writeFile(temporary, `${JSON.stringify({ ...drums, libraryPath }, null, 2)}\n`);
  await rename(temporary, join(outputRoot, "drums.json"));
} finally {
  await rm(temporary, { force: true });
}
console.log(`Electronic drums, recorded pianos, orchestral soundpacks, and drumkits ready: ${outputRoot}`);
