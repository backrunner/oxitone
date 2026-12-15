import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, stat, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { createPluginPreset, validatePreset } from "@oxitone/core";
import { currentTargetId, inspectOxp, packOxp } from "@oxitone/oxp";
import { oxpPluginSpecSchema } from "@oxitone/protocol";
import { runOxpCommand } from "../../src/oxp.js";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<void>)[] = [];
afterEach(async () => {
  for (const fn of cleanup.splice(0).reverse()) await fn();
});

async function compileGainFixture(dir: string): Promise<{ lib: string; manifest: Record<string, unknown> }> {
  const repo = fileURLToPath(new URL("../../../../", import.meta.url));
  const ext = process.platform === "darwin" ? "dylib" : process.platform === "win32" ? "dll" : "so";
  const lib = join(dir, `gain.${ext}`);
  await promisify(execFile)("cc", [
    "-std=c11",
    "-shared",
    "-fPIC",
    "-O2",
    "-I",
    join(repo, "include"),
    join(repo, "crates/render/tests/fixtures/gain.c"),
    "-o",
    lib,
  ]);
  const manifest = JSON.parse(await readFile(join(repo, "crates/render/tests/fixtures/gain.json"), "utf8"));
  return { lib, manifest };
}

describe("OXP standalone .ts DAW assignment, target lock preservation & CLI install/verify/typegen", () => {
  it("assigns local and global OXP plugins cleanly in a standalone .ts project without oxitone.json", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-standalone-"));
    cleanup.push(() => rm(dir, { recursive: true, force: true }));
    const root = join(dir, "song");
    const globalDir = join(dir, "global");
    await mkdir(join(root, "plugins"), { recursive: true });
    await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
    await mkdir(globalDir, { recursive: true });
    await symlink(
      fileURLToPath(new URL("../../../core", import.meta.url)),
      join(root, "node_modules/@oxitone/core"),
      "dir",
    );

    const prevEnv = process.env.OXITONE_PLUGINS_DIR;
    process.env.OXITONE_PLUGINS_DIR = globalDir;
    cleanup.push(async () => {
      if (prevEnv === undefined) delete process.env.OXITONE_PLUGINS_DIR;
      else process.env.OXITONE_PLUGINS_DIR = prevEnv;
    });

    const { lib, manifest } = await compileGainFixture(dir);
    const target = currentTargetId();
    await packOxp({
      outputPath: join(root, "plugins/fixture.gain.oxp"),
      format: "solid",
      plugin: oxpPluginSpecSchema.parse({
        ...manifest,
        displayName: "Standalone Gain",
        vendor: "Oxitone",
      }),
      targets: [{ target, filePath: lib }],
    });

    const entryPath = join(root, "song.ts");
    await writeFile(join(root, "package.json"), JSON.stringify({ name: "standalone-oxp", type: "module" }));
    await writeFile(
      entryPath,
      [
        "import { Pattern, Project, wavetable } from '@oxitone/core';",
        "export default function createProject() {",
        "  const project = new Project({ name: 'Standalone', seed: 7 }).withPluginPolicy('any');",
        "  const ch = project.addChannel({ name: 'Synth', instrument: wavetable({ level: 0.6 }) });",
        "  project.addTrack('T').use(ch).add(new Pattern({ lengthBeats: 2, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] })).at({ bar: 1 });",
        "  return project;",
        "}",
        "",
      ].join("\n"),
    );

    const doc = await ProjectDocument.open({ entry: entryPath });
    cleanup.push(async () => doc.close());
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");

    const gainEntry = doc.view.plugins.find((p) => p.pluginId === "fixture.gain")!;
    expect(gainEntry.source).toBe("oxp-project");
    const channelId = doc.frame!.snapshot.channels[0]!.id;

    // Must succeed without EditScopeConflict: oxpPlugins!
    await doc.assignPlugin(doc.view.revision, {
      plugin: gainEntry.handle,
      owner: channelId,
      target: "channelInsert",
    });
    expect(doc.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual(["fixture.gain"]);
    expect(doc.frame!.oxpPlugins).toHaveLength(1);
    expect(doc.frame!.oxpPlugins[0]!.expectedBinaryHash).toMatch(/^[a-f0-9]{64}$/);
    const fxPreset = createPluginPreset(
      { pluginId: "fixture.gain", pluginVersion: "1.0.0", parameters: { gain: 0.75 } },
      "effect",
    );
    expect(
      validatePreset(fxPreset, { allowPlugins: "any", loadBuiltins: false, oxpPlugins: doc.frame!.oxpPlugins }),
    ).toEqual(fxPreset);
    const songText = doc.view.files.find((f) => f.path === entryPath)!.text;
    expect(songText).toContain("withOxpRegistration");
    expect(songText).toContain("plugins/fixture.gain.oxp");
    expect(songText).not.toContain("/private/");

    await doc.save(doc.view.revision);
    doc.close();

    const reopened = await ProjectDocument.open({ entry: entryPath });
    cleanup.push(async () => reopened.close());
    expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
    expect(reopened.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual(["fixture.gain"]);
    expect(reopened.view.plugins.filter((p) => p.pluginId === "fixture.gain")).toHaveLength(1);
  });

  it("handles oxitone oxp install solid<->bundle swap, verify --sha256, and typegen --out", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-cli-"));
    cleanup.push(() => rm(dir, { recursive: true, force: true }));
    const projectRoot = join(dir, "proj");
    await mkdir(join(projectRoot, "src"), { recursive: true });
    await writeFile(join(projectRoot, "src/song.ts"), "export {};\n");
    await writeFile(
      join(projectRoot, "oxitone.json"),
      `${JSON.stringify({ formatVersion: 1, entry: "src/song.ts", sourceRoots: ["src"], plugins: { dependencies: {} } }, null, 2)}\n`,
    );

    const { lib, manifest } = await compileGainFixture(dir);
    const target = currentTargetId();
    const spec = oxpPluginSpecSchema.parse({
      ...manifest,
      displayName: "CLI Swap Gain",
      vendor: "Oxitone",
    });

    const solidSrc = join(dir, "src-solid/fixture.gain.oxp");
    const bundleSrc = join(dir, "src-bundle/fixture.gain.oxp");
    const solidRes = await packOxp({
      outputPath: solidSrc,
      format: "solid",
      plugin: spec,
      targets: [{ target, filePath: lib }],
    });
    const bundleRes = await packOxp({
      outputPath: bundleSrc,
      format: "bundle",
      plugin: spec,
      targets: [{ target, filePath: lib }],
    });

    // Install solid first, then replace with bundle (solid -> bundle swap).
    await runOxpCommand(["install", solidSrc, "--project", projectRoot]);
    const installedPath = join(projectRoot, "plugins/fixture.gain.oxp");
    expect((await stat(installedPath)).isFile()).toBe(true);
    expect((await inspectOxp(installedPath)).oxpSha256).toBe(solidRes.oxpSha256);

    await runOxpCommand(["install", bundleSrc, "--project", projectRoot]);
    expect((await stat(installedPath)).isDirectory()).toBe(true);
    expect((await inspectOxp(installedPath)).oxpSha256).toBe(bundleRes.oxpSha256);

    // Self-install on already-installed path is a safe no-op.
    await runOxpCommand(["install", installedPath, "--project", projectRoot]);
    expect((await inspectOxp(installedPath)).oxpSha256).toBe(bundleRes.oxpSha256);

    // verify --sha256 succeeds on match and fails on mismatch.
    await runOxpCommand(["verify", installedPath, "--sha256", bundleRes.oxpSha256]);
    await expect(runOxpCommand(["verify", installedPath, "--sha256", "0".repeat(64)])).rejects.toThrow();

    // typegen --out writes to custom path.
    const customDts = join(dir, "custom-types/oxp.d.ts");
    await runOxpCommand(["typegen", "--project", projectRoot, "--out", customDts]);
    const dtsText = await readFile(customDts, "utf8");
    expect(dtsText).toContain('"fixture.gain"');
  });
});
