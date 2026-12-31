import { execFileSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { oxpError } from "../format.js";
import { generatePluginDts } from "../typegen.js";
import { inspectDistributable, NPM_REGISTRY, npmManifest } from "./profile.js";
import { npmIntegrity, verifyOxpTarball } from "./archive.js";

export interface OxpPublishOptions {
  repository: string;
  licensePath?: string;
  outputDirectory?: string;
}

export type OxpPublishMode = "dry-run" | "stage" | "publish";

export async function packOxpNpm(input: string, options: OxpPublishOptions) {
  const inspected = await inspectDistributable(input);
  const plugin = inspected.manifest.plugin;
  const metadata = npmManifest(plugin, options.repository);
  const spec = metadata.name + "@" + metadata.version;
  const directory = await mkdtemp(join(tmpdir(), "oxp-pack-"));
  try {
    await copyFile(input, join(directory, "plugin.oxp"));
    await writeFile(join(directory, "package.json"), JSON.stringify(metadata, null, 2) + "\n");
    await writeFile(join(directory, "index.d.ts"), generatePluginDts(plugin, plugin.displayName));
    await writeFile(
      join(directory, "README.md"),
      [
        "# " + plugin.pluginId,
        "",
        "Native Oxitone " + plugin.kind + ". Minimum host " + plugin.minHostVersion + ".",
        "",
        "Install with `oxitone oxp install " + spec + " --global`. Review the publisher before loading native code.",
        "",
        "Source: https://github.com/" + options.repository,
        "",
      ].join("\n"),
    );
    if (options.licensePath) await copyFile(options.licensePath, join(directory, "LICENSE"));
    execFileSync("npm", ["pack", "--offline", "--ignore-scripts", "--silent"], { cwd: directory });
    const filename = metadata.name.slice(1).replace("/", "-") + "-" + metadata.version + ".tgz";
    const bytes = await readFile(join(directory, filename));
    const integrity = npmIntegrity(bytes);
    const { pkg } = await verifyOxpTarball(bytes, spec, directory, integrity);
    if (pkg.oxpSha256 !== inspected.oxpSha256) throw oxpError("OXP changed while packing");
    const output = resolve(options.outputDirectory ?? ".");
    await mkdir(output, { recursive: true });
    const path = join(output, filename);
    await writeFile(path, bytes, { flag: "wx" });
    return { path, receipt: { spec, integrity, oxpSha256: pkg.oxpSha256 } };
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

/** A dry run is always local. `npm stage publish` itself creates public state. */
export async function publishOxpNpm(
  packed: Awaited<ReturnType<typeof packOxpNpm>>,
  mode: OxpPublishMode,
  provenance = false,
) {
  if (!["dry-run", "publish", "stage"].includes(mode)) throw oxpError("An explicit npm publication mode is required");
  const directory = await mkdtemp(join(tmpdir(), "oxp-publish-"));
  try {
    const { spec, integrity, oxpSha256 } = packed.receipt;
    const bytes = await readFile(packed.path);
    const { pkg } = await verifyOxpTarball(bytes, spec, directory, integrity);
    if (pkg.oxpSha256 !== oxpSha256) throw oxpError("OXP release receipt differs from tarball");
    // Publish precisely the checked bytes, even if the source was replaced concurrently.
    const path = join(directory, "release.tgz");
    await writeFile(path, bytes, { flag: "wx" });
    const args = [
      ...(mode === "stage" ? ["stage"] : []),
      "publish",
      path,
      "--access=public",
      "--ignore-scripts",
      "--registry=" + NPM_REGISTRY,
    ];
    if (pkg.manifest.plugin.pluginVersion.includes("-")) args.push("--tag=next");
    if (mode === "dry-run") args.push("--offline", "--dry-run", "--provenance=false");
    else if (provenance) args.push("--provenance");
    execFileSync("npm", args, { cwd: directory, stdio: "inherit" });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}
