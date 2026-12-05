import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { buildPlugins } from "../plugins.js";
import { prepareSongAssets } from "./acoustic-assets.js";
import { outputRoot } from "./paths.js";

await mkdir(outputRoot, { recursive: true });
const [drums] = await buildPlugins(join(outputRoot, "plugins"));
await writeFile(join(outputRoot, "drums.json"), `${JSON.stringify(drums, null, 2)}\n`);
await prepareSongAssets();
console.log(`Electronic drums, recorded pianos, orchestral soundpacks, and drumkits ready: ${outputRoot}`);
