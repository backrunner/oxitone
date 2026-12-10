import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, expect, it } from "vitest";
import { currentTargetId, packOxp } from "@oxitone/oxp";
import { oxpPluginSpecSchema } from "@oxitone/protocol";
import { runOxpCommand } from "../../src/oxp.js";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<void>)[] = [];
afterEach(async () => {
  for (const fn of cleanup.splice(0).reverse()) await fn();
});

it("syncs project-local and global OXP plugins cleanly between DAW and Code via oxitone.json without polluting song.ts", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-daw-sync-"));
  cleanup.push(() => rm(dir, { recursive: true, force: true }));
  const root = join(dir, "song");
  const globalDir = join(dir, "global-oxp");
  await mkdir(join(root, "src"), { recursive: true });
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

  // Compile two real ABI 1.0 C fixtures: project-local gain (solid + declarative UI) and global configuration (bundle).
  const repo = fileURLToPath(new URL("../../../../", import.meta.url));
  const ext = process.platform === "darwin" ? "dylib" : process.platform === "win32" ? "dll" : "so";
  const target = currentTargetId();

  const gainLib = join(dir, `gain.${ext}`);
  await promisify(execFile)("cc", [
    "-std=c11",
    "-shared",
    "-fPIC",
    "-O2",
    "-I",
    join(repo, "include"),
    join(repo, "crates/render/tests/fixtures/gain.c"),
    "-o",
    gainLib,
  ]);
  const gainManifest = JSON.parse(await readFile(join(repo, "crates/render/tests/fixtures/gain.json"), "utf8"));
  const localOxp = await packOxp({
    outputPath: join(root, "plugins/fixture.gain.oxp"),
    format: "solid",
    compression: "deflate",
    plugin: oxpPluginSpecSchema.parse({
      ...gainManifest,
      displayName: "Local Gain",
      vendor: "Oxitone",
      license: "MPL-2.0",
    }),
    targets: [{ target, filePath: gainLib }],
    ui: {
      declarative: {
        uiVersion: "1.0",
        title: "Local Gain UI",
        size: { width: 480, height: 320 },
        pages: [
          {
            id: "main",
            title: "Main",
            groups: [
              {
                id: "g1",
                title: "Gain",
                columns: 1,
                controls: [{ kind: "knob", parameter: "gain", label: "Gain" }],
              },
            ],
          },
        ],
      },
    },
  });

  const cfgLib = join(dir, `configuration.${ext}`);
  await promisify(execFile)("cc", [
    "-std=c11",
    "-shared",
    "-fPIC",
    "-O2",
    "-I",
    join(repo, "include"),
    fileURLToPath(new URL("../fixtures/configuration.c", import.meta.url)),
    "-o",
    cfgLib,
  ]);
  const globalOxp = await packOxp({
    outputPath: join(globalDir, "fixture.configuration.oxp"),
    format: "bundle",
    plugin: oxpPluginSpecSchema.parse({
      pluginId: "fixture.configuration",
      pluginVersion: "1.0.0",
      abiMajor: 1,
      abiMinor: 0,
      minHostVersion: "0.1.0",
      kind: "effect",
      inputLayout: "stereo",
      outputLayout: "stereo",
      sidechainInput: false,
      reportsTail: false,
      displayName: "Global Config FX",
      vendor: "Oxitone",
      license: "MPL-2.0",
      parameters: [
        {
          id: "band.2.gain",
          label: "Band gain",
          unit: "normalized",
          min: 0,
          max: 2,
          default: 1,
          smoothing: "none",
          rate: "audio",
          automation: true,
          mapping: "linear",
        },
        {
          id: "mix",
          label: "Plugin mix",
          unit: "normalized",
          min: 0,
          max: 1,
          default: 1,
          smoothing: "none",
          rate: "audio",
          automation: true,
          mapping: "linear",
        },
      ],
    }),
    targets: [{ target, filePath: cfgLib }],
  });

  await writeFile(join(root, "package.json"), JSON.stringify({ name: "oxp-daw-song", type: "module" }));
  await writeFile(
    join(root, "oxitone.json"),
    `${JSON.stringify(
      {
        formatVersion: 1,
        entry: "src/song.ts",
        sourceRoots: ["src"],
        plugins: { policy: "any", dependencies: {} },
      },
      null,
      2,
    )}\n`,
  );
  await writeFile(
    join(root, "src/song.ts"),
    [
      "import { Pattern, Project, wavetable } from '@oxitone/core';",
      "export default function createProject() {",
      "  const project = new Project({ name: 'OXP DAW Sync', seed: 11 });",
      "  const lead = project.addChannel({ name: 'Lead', instrument: wavetable({ level: 0.7 }) });",
      "  project.addTrack('Lead').use(lead).add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }] })).at({ bar: 1 });",
      "  return project;",
      "}",
      "",
    ].join("\n"),
  );

  const doc = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  expect(doc.view.files.map((f) => f.path)).toContain(join(root, "oxitone.json"));

  // Discovery finds both project-local and global OXP plugins without dlopen.
  const localCatalog = doc.view.plugins.find((p) => p.pluginId === "fixture.gain")!;
  const globalCatalog = doc.view.plugins.find((p) => p.pluginId === "fixture.configuration")!;
  expect(localCatalog).toMatchObject({ source: "oxp-project", availability: "available", validation: "unverified" });
  expect(globalCatalog).toMatchObject({ source: "oxp-global", availability: "available", validation: "unverified" });

  const channelId = doc.frame!.snapshot.channels[0]!.id;

  // Assign project-local solid OXP effect.
  await doc.assignPlugin(doc.view.revision, {
    plugin: localCatalog.handle,
    owner: channelId,
    target: "channelInsert",
  });
  // Assign global bundle OXP effect.
  await doc.assignPlugin(doc.view.revision, {
    plugin: globalCatalog.handle,
    owner: channelId,
    target: "channelInsert",
  });

  // Verify song.ts stays 100% clean declarative code (no binary paths, no inline manifests!).
  const songText = doc.view.files.find((f) => f.path === join(root, "src/song.ts"))!.text;
  expect(songText).toContain("fixture.gain");
  expect(songText).toContain("fixture.configuration");
  expect(songText).not.toContain("withPluginRegistration");
  expect(songText).not.toContain("withOxpRegistration");
  expect(songText).not.toContain(".dylib");
  expect(songText).not.toContain(".oxp");

  // Verify oxitone.json was atomically updated with scoped dependencies + SHA-256 locks.
  const manifestJson = JSON.parse(doc.view.files.find((f) => f.path === join(root, "oxitone.json"))!.text);
  expect(manifestJson.plugins.dependencies["fixture.gain"]).toEqual({
    version: "^1.0.0",
    scope: "project",
    sha256: localOxp.oxpSha256,
  });
  expect(manifestJson.plugins.dependencies["fixture.configuration"]).toEqual({
    version: "^1.0.0",
    scope: "global",
    sha256: globalOxp.oxpSha256,
  });

  // Verify bundled declarative UI from fixture.gain.oxp automatically surfaces in frame.pluginUis!
  expect(doc.frame!.pluginUis).toEqual(
    expect.arrayContaining([expect.objectContaining({ pluginId: "fixture.gain", title: "Local Gain UI" })]),
  );

  // Undo reverts BOTH src/song.ts and oxitone.json atomically; Redo restores them!
  await doc.undo(doc.view.revision);
  const undoneManifest = JSON.parse(doc.view.files.find((f) => f.path === join(root, "oxitone.json"))!.text);
  expect(undoneManifest.plugins.dependencies["fixture.configuration"]).toBeUndefined();
  expect(doc.frame!.snapshot.channels[0]!.effectChain).toHaveLength(1);

  await doc.redo(doc.view.revision);
  expect(doc.frame!.snapshot.channels[0]!.effectChain).toHaveLength(2);

  // Save atomically persists both src/song.ts and oxitone.json, and reopening restores exact state.
  await doc.save(doc.view.revision);
  doc.close();

  const reopened = await ProjectDocument.open({ entry: root });
  cleanup.push(async () => reopened.close());
  expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
  expect(reopened.frame!.snapshot.channels[0]!.effectChain.map((e) => e.pluginId)).toEqual([
    "fixture.gain",
    "fixture.configuration",
  ]);
  expect(reopened.frame!.oxpPlugins).toHaveLength(2);

  // CLI `oxitone oxp typegen` generates `.oxitone/plugins.d.ts` covering both declared OXP plugins.
  await runOxpCommand(["typegen", "--project", root]);
  const dts = await readFile(join(root, ".oxitone/plugins.d.ts"), "utf8");
  expect(dts).toContain('"fixture.gain"');
  expect(dts).toContain('"fixture.configuration"');
  expect(dts).toContain('"band.2.gain"?: number');
});
