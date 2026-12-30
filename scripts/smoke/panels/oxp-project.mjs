/** Two real source-backed projects with only local, hash-pinned OXP dependencies. */
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { openOxp, readOxpDeclarativeUi } from "../../../packages/oxp/dist/index.js";
import { pluginUiManifestSchema } from "../../../packages/protocol/dist/index.js";
import { buildOxpPlugins } from "../../build-oxp-plugins.mjs";
import { phrase } from "./phrase.mjs";

export const pairs = [
  ["oxitone.bitwave", "oxitone.patina"],
  ["example.drums", "fixture.gain"],
];

export function packPanels(outDir) {
  return buildOxpPlugins({ plugins: pairs.flat(), outDir });
}

export async function readPanel(record) {
  const pkg = await openOxp(record.path);
  return pluginUiManifestSchema.parse(await readOxpDeclarativeUi(pkg));
}

export async function createStandalone(id, root, cli, plugins, { peer = false } = {}) {
  const load = (file) => import(pathToFileURL(join(cli, "dist", file)).href);
  const { createProject } = await load("project-cmd/init.js");
  const { packProject } = await load("source/index.js");
  const ids = pairs.find((pair) => pair.includes(id));
  const [instrument, effect] = ids;
  const directory = join(root, "standalone");
  await createProject(directory, plugins[id].displayName);
  const path = join(directory, "oxitone.json");
  const manifest = JSON.parse(await readFile(path, "utf8"));
  const dependencies = {};
  await mkdir(join(directory, "plugins"), { recursive: true });
  for (const name of ids) {
    const pkg = plugins[name];
    const relative = `plugins/${name}.oxp`;
    await copyFile(pkg.path, join(directory, relative));
    dependencies[name] = {
      version: pkg.pluginVersion,
      scope: "project",
      path: relative,
      sha256: pkg.oxpSha256,
      targets: { [pkg.target]: { sha256: pkg.binarySha256 } },
    };
  }
  manifest.plugins = {
    loadBuiltins: false,
    resolveGlobal: false,
    policy: "any",
    directories: ["plugins"],
    dependencies,
  };
  await writeFile(path, JSON.stringify(manifest));
  const code = `import { Pattern, Project, instrumentPlugin, effectPlugin } from "oxitone";

const project = new Project({ name: "${plugins[id].displayName}", sampleRate: 48000, blockSize: 128, seed: 392 });
project.setTempo(120);
const channel = project.addChannel({ name: "Studio", level: 0.55, instrument: instrumentPlugin("${instrument}") });
channel.addEffect(effectPlugin("${effect}"));
${
  peer
    ? `const other = project.addChannel({ name: "Second instance", instrument: instrumentPlugin("${instrument}") });
other.addEffect(effectPlugin("${effect}"));`
    : ""
}
${phrase(instrument === "example.drums" ? "drumkit" : "wavetable")}
export default project;
`;
  await writeFile(join(directory, "src/song.ts"), code);
  return packProject(directory);
}
