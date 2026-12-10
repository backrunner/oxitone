import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { promisify } from "node:util";
import type { RegisterOxpOptions } from "@oxitone/protocol";
import { inspectOxp } from "oxitone/oxp";
import { prepareSongAssets } from "../instruments/acoustic-assets.js";
import { outputRoot } from "../paths.js";
import { collectSnapshotPluginIds, repoRoot } from "../plugin.js";
import { createDubstepSong } from "../song.js";

const execute = promisify(execFile);

interface BuiltOxpIndex {
  plugins: Record<
    string,
    {
      pluginId: string;
      pluginVersion: string;
      path: string;
      oxpSha256: string;
      binarySha256: string;
    }
  >;
}

const pluginsDir = join(outputRoot, "plugins");
await mkdir(pluginsDir, { recursive: true });
await prepareSongAssets();

const snapshot = createDubstepSong().snapshot();
const pluginIds = collectSnapshotPluginIds(snapshot);
const sharedOut = join(repoRoot, "target", "oxp-plugins");

await execute(
  process.execPath,
  [join(repoRoot, "scripts", "build-oxp-plugins.mjs"), "--plugins", pluginIds.join(","), "--out", sharedOut, "--json"],
  { cwd: repoRoot, maxBuffer: 16 * 1024 * 1024 },
);

const index = JSON.parse(await readFile(join(sharedOut, "index.json"), "utf8")) as BuiltOxpIndex;
const registrations: RegisterOxpOptions[] = [];
const keepFiles = new Set<string>();
const temporary = join(pluginsDir, `.prepare-${randomUUID()}`);

try {
  for (const id of pluginIds) {
    const rec = index.plugins[id];
    if (!rec) throw new Error(`Missing built OXP package for ${id}`);
    const bytes = await readFile(rec.path);
    const fileName = `${id}-${rec.oxpSha256.slice(0, 16)}.oxp`;
    const pinnedPath = join(pluginsDir, fileName);
    keepFiles.add(fileName);
    // Snapshot the OXP archive into outputRoot so live preview outlives shared cache rebuilds.
    await writeFile(temporary, bytes, { mode: 0o644 });
    await rename(temporary, pinnedPath);
    const verified = await inspectOxp(pinnedPath);
    if (verified.oxpSha256 !== rec.oxpSha256) throw new Error(`OXP package ${id} changed during preparation`);
    registrations.push({
      path: pinnedPath,
      expectedOxpHash: verified.oxpSha256,
      expectedBinaryHash: rec.binarySha256,
    });
  }
  for (const name of await readdir(pluginsDir)) {
    if (name.endsWith(".oxp") && !keepFiles.has(name)) {
      await rm(join(pluginsDir, name), { force: true });
    }
  }
  await writeFile(
    temporary,
    `${JSON.stringify({ loadBuiltins: false, allowPlugins: "any", plugins: registrations }, null, 2)}\n`,
  );
  await rename(temporary, join(outputRoot, "oxp-manifest.json"));
} finally {
  await rm(temporary, { force: true });
}
console.log(
  `Prepared ${registrations.length} standalone .oxp plugins, recorded pianos, orchestral soundpacks, and drumkits: ${outputRoot}`,
);
