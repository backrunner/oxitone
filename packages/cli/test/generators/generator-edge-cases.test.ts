import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<unknown>)[] = [];

afterEach(async () => {
  while (cleanup.length > 0) {
    await cleanup.pop()!();
  }
});

function wavBytes(seconds: number): Buffer {
  const frames = Math.round(48_000 * seconds);
  const data = Buffer.alloc(frames * 2);
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(48_000, 24);
  header.writeUInt32LE(96_000, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

async function waitFor<T>(fn: () => T | undefined, timeoutMs = 10_000): Promise<T> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const value = fn();
    if (value !== undefined) return value;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error("Timed out waiting for condition");
}

async function createModuleProject() {
  const root = await mkdtemp(join(tmpdir(), "oxitone-gen-edge-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  await symlink(
    fileURLToPath(new URL("../../../protocol", import.meta.url)),
    join(root, "node_modules/@oxitone/protocol"),
    "dir",
  );
  const previous = process.env.OXITONE_MCP_CONFIG;
  const userConfig = join(root, "user-mcp.json");
  process.env.OXITONE_MCP_CONFIG = userConfig;
  cleanup.push(async () => {
    if (previous === undefined) delete process.env.OXITONE_MCP_CONFIG;
    else process.env.OXITONE_MCP_CONFIG = previous;
  });

  const longWav = join(root, "long-song.wav");
  await writeFile(longWav, wavBytes(20));

  const pkgDir = join(root, "node_modules/@acme/gen-pack");
  await mkdir(pkgDir, { recursive: true });
  await writeFile(
    join(pkgDir, "package.json"),
    JSON.stringify({ name: "@acme/gen-pack", version: "1.0.0", oxitone: { generators: "./oxitone-generators.json" } }),
  );
  await writeFile(
    join(pkgDir, "oxitone-generators.json"),
    JSON.stringify({
      formatVersion: 1,
      generators: [
        {
          kind: "module",
          generatorId: "acme.pack",
          version: "1.0.0",
          displayName: "Acme Pack",
          vendor: "Acme",
          entry: "./gen.mts",
          actions: [
            { id: "make_chords", title: "Chords", kind: "generatePattern", fields: [] },
            { id: "bad_notes", title: "Bad Notes", kind: "generatePattern", fields: [] },
            { id: "long_song", title: "Long Song", kind: "generateAudio", fields: [] },
          ],
        },
      ],
    }),
  );
  await writeFile(
    join(pkgDir, "gen.mts"),
    `
export default {
  async executeAction(req: { actionId: string }) {
    if (req.actionId === "bad_notes") {
      return {
        kind: "pattern",
        label: "Broken",
        lengthBeats: 4,
        notes: [{ pitch: 999, start: 0, duration: 1, velocity: 0.8 }],
      };
    }
    if (req.actionId === "long_song") {
      return {
        kind: "audioTakes",
        takes: [{ label: "Full Song", path: ${JSON.stringify(longWav)}, durationBeats: 4 }],
      };
    }
    return {
      kind: "pattern",
      label: "Hook",
      lengthBeats: 4,
      notes: [
        { pitch: 60, start: 0, duration: 1, velocity: 0.8 },
        { pitch: 64, start: 1, duration: 1, velocity: 0.75 },
      ],
    };
  },
};
`,
  );
  await writeFile(
    join(root, "package.json"),
    JSON.stringify({ name: "edge-song", dependencies: { "@acme/gen-pack": "1.0.0" } }),
  );
  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    "import { Project, chord } from '@oxitone/core'; const p = new Project(); p.setTempo(120); const ch = p.addChannel(); p.addTrack('Lead').use(ch).pattern(chord(60, 'major')).at({ bar: 1 }); export default p;\n",
  );
  return { root, entry, userConfig };
}

it("surfaces schema-invalid user MCP config as a diagnostic catalog entry instead of failing document open", async () => {
  const { root, entry, userConfig } = await createModuleProject();
  await writeFile(userConfig, JSON.stringify({ formatVersion: 1, generators: [{ invalid: true }] }));
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  try {
    expect(doc.view.status).toBe("ready");
    expect(doc.view.generators?.find((g) => g.generatorId === "user.config")?.status).toBe("invalid");
  } finally {
    doc.close();
  }
});

it("commits editable patterns, rejects malformed module notes cleanly, and bar-snaps long audio past SampleStretchRange", async () => {
  const { root, entry } = await createModuleProject();
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  try {
    const handle = "pkg:@acme/gen-pack:acme.pack";
    await doc.generatorCommand(0, {
      kind: "run",
      generator: handle,
      actionId: "make_chords",
      values: {},
      startBeat: 4,
      durationBeats: 4,
    });
    const patternArtifact = await waitFor(() => doc.view.generatorTakes?.find((a) => a.kind === "pattern"));
    await doc.generatorCommand(0, { kind: "commit", artifactId: patternArtifact.id, startBeat: 4, fitMode: "off" });
    const site = doc.view.sites.find((s) => s.label.startsWith("genPattern") && s.scope === "definition")!;
    await doc.edit(doc.view.revision, site.handle, [
      { select: site.outputs[0]!.select, expect: site.outputs[0]!.note, set: { ...site.outputs[0]!.note, pitch: 62 } },
    ]);
    await doc.save(doc.view.revision);
    expect(await readFile(entry, "utf8")).toContain("new Pattern(");

    await doc.generatorCommand(doc.view.revision, {
      kind: "run",
      generator: handle,
      actionId: "bad_notes",
      values: {},
      startBeat: 0,
      durationBeats: 4,
    });
    const failedJob = await waitFor(() =>
      doc.view.generatorJobs?.find((j) => j.actionId === "bad_notes" && j.status === "failed"),
    );
    expect(failedJob.error?.message).toMatch(/Invalid generator output/i);
    expect(doc.view.generatorTakes?.filter((a) => a.kind === "pattern")).toHaveLength(1);

    await doc.generatorCommand(doc.view.revision, {
      kind: "run",
      generator: handle,
      actionId: "long_song",
      values: {},
      startBeat: 0,
      durationBeats: 4,
    });
    const longTake = await waitFor(() => doc.view.generatorTakes?.find((a) => a.kind === "audioTake"));
    await doc.generatorCommand(doc.view.revision, {
      kind: "commit",
      artifactId: longTake.id,
      startBeat: 0,
      durationBeats: 4,
      fitMode: "stretch",
    });
    expect(doc.frame!.snapshot.sampleClips[0]).toMatchObject({
      tempoSync: "stretch",
      durationBeats: { numerator: 40, denominator: 1 },
    });
  } finally {
    doc.close();
  }
});
