import { ESLint } from "eslint";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";
import tseslint from "typescript-eslint";
import { afterEach, expect, it } from "vitest";
import type { GeneratorCommand } from "@oxitone/protocol";
import { ProjectDocument } from "../../src/source/index.js";

const cleanups: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  while (cleanups.length > 0) await cleanups.pop()!();
});

function wavBytes(seconds: number, freqHz = 220): Buffer {
  const frames = Math.round(48_000 * seconds);
  const data = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++)
    data.writeInt16LE(Math.round(Math.sin((2 * Math.PI * freqHz * i) / 48_000) * 8000), i * 2);
  const h = Buffer.alloc(44);
  h.write("RIFF", 0);
  h.writeUInt32LE(36 + data.length, 4);
  h.write("WAVEfmt ", 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(48_000, 24);
  h.writeUInt32LE(96_000, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write("data", 36);
  h.writeUInt32LE(data.length, 40);
  return Buffer.concat([h, data]);
}

async function commitGenerated(
  doc: ProjectDocument,
  generator: string,
  actionId: string,
  commit: Omit<Extract<GeneratorCommand, { kind: "commit" }>, "kind" | "artifactId">,
  sourceClip?: { sample: number; clip: number },
) {
  await doc.generatorCommand(doc.view.revision, {
    kind: "run",
    generator,
    actionId,
    values: {},
    startBeat: commit.startBeat,
    durationBeats: commit.durationBeats ?? 4,
    ...(sourceClip ? { sourceClip } : {}),
  });
  const kind = actionId === "mk_pat" ? "pattern" : actionId === "mk_take" ? "audioTake" : "audioStems";
  const deadline = Date.now() + 10_000;
  while (Date.now() < deadline) {
    const found = doc.view.generatorTakes?.find((a) => a.kind === kind);
    if (found) {
      await doc.generatorCommand(doc.view.revision, { kind: "commit", artifactId: found.id, ...commit });
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(`Timed out waiting for ${kind}`);
}

it("round-trips generator pattern, audioTake, and audioStems with ESLint and Prettier cleanliness", async () => {
  const root = await mkdtemp(join(tmpdir(), "oxitone-gen-roundtrip-"));
  cleanups.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  for (const pkg of ["core", "protocol"]) {
    await symlink(
      fileURLToPath(new URL(`../../../${pkg}`, import.meta.url)),
      join(root, "node_modules/@oxitone", pkg),
      "dir",
    );
  }
  const wav = join(root, "take.wav");
  const stemA = join(root, "stem-a.wav");
  await writeFile(wav, wavBytes(0.5, 220));
  await writeFile(stemA, wavBytes(0.5, 330));

  const pkgDir = join(root, "node_modules/@acme/gen-rt");
  await mkdir(pkgDir, { recursive: true });
  await writeFile(
    join(pkgDir, "package.json"),
    JSON.stringify({ name: "@acme/gen-rt", version: "1.0.0", oxitone: { generators: "./oxitone-generators.json" } }),
  );
  await writeFile(
    join(pkgDir, "oxitone-generators.json"),
    JSON.stringify({
      formatVersion: 1,
      generators: [
        {
          kind: "module",
          generatorId: "acme.gen",
          version: "1.0.0",
          displayName: "RT Gen",
          vendor: "Acme",
          entry: "./gen.mjs",
          actions: [
            { id: "mk_pat", title: "P", kind: "generatePattern", fields: [] },
            { id: "mk_take", title: "T", kind: "generateAudio", fields: [] },
            { id: "mk_stems", title: "S", kind: "transformAudio", fields: [] },
          ],
        },
      ],
    }),
  );
  await writeFile(
    join(pkgDir, "gen.mjs"),
    `export default { async executeAction({ actionId }) {
      if (actionId === "mk_pat") return { kind: "pattern", label: "Hook", lengthBeats: 4, notes: [{ pitch: 64, start: 2, duration: 1, velocity: 0.7 }, { pitch: 60, start: 0, duration: 1, velocity: 0.8 }] };
      if (actionId === "mk_take") return { kind: "audioTakes", takes: [{ label: "Take", path: ${JSON.stringify(wav)}, durationBeats: 4 }] };
      return { kind: "audioStems", label: "Stems", stems: [{ name: "StemA", path: ${JSON.stringify(stemA)} }] };
    } };\n`,
  );
  await writeFile(
    join(root, "package.json"),
    JSON.stringify({ name: "gen-rt", dependencies: { "@acme/gen-rt": "1.0.0" } }),
  );

  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    `import type { Project } from "@oxitone/core";\nimport { createSong } from "./helper.js";\n\nexport default createSong();\n`,
  );
  await writeFile(
    join(root, "helper.ts"),
    `import { Project, chord } from "@oxitone/core";\nexport function createSong() { const p = new Project({ seed: 5 }); const ch = p.addChannel(); p.addTrack("Lead").use(ch).pattern(chord(60, "major")).at({ bar: 1 }); return p; }\n`,
  );

  const eslint = new ESLint({
    overrideConfigFile: true,
    overrideConfig: [
      ...tseslint.configs.recommended,
      { rules: { "no-duplicate-imports": "error", "@typescript-eslint/no-unused-vars": "error" } },
    ],
  });
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");

  const handle = "pkg:@acme/gen-rt:acme.gen";
  await commitGenerated(doc, handle, "mk_pat", { startBeat: 4, fitMode: "off" });
  let text = doc.view.files.find((f) => f.path === entry)!.text;
  expect(await prettier.check(text, { filepath: entry })).toBe(true);
  expect((await eslint.lintText(text, { filePath: entry }))[0]!.messages.filter((m) => m.severity === 2)).toEqual([]);
  expect(text).toContain("import type { Project }");
  expect(text).toContain('import { Pattern } from "@oxitone/core";');

  const defSite = doc.view.sites.find((s) => s.label.startsWith("genPattern") && s.scope === "definition")!;
  await doc.edit(doc.view.revision, defSite.handle, [
    {
      select: defSite.outputs[0]!.select,
      expect: defSite.outputs[0]!.note,
      set: { ...defSite.outputs[0]!.note, pitch: 62 },
    },
  ]);
  text = doc.view.files.find((f) => f.path === entry)!.text;
  expect(text).not.toContain(".edit(");
  expect(text).toContain("pitch: 62");
  expect(
    doc.view.sites.find((s) => s.scope === "reference" && s.fileName === entry && s.placements.length === 1),
  ).toBeDefined();

  await commitGenerated(doc, handle, "mk_take", { startBeat: 8, durationBeats: 4, fitMode: "stretch" });
  await commitGenerated(
    doc,
    handle,
    "mk_stems",
    { startBeat: 8, durationBeats: 4, fitMode: "stretch", muteSourceClip: true },
    { sample: 0, clip: 0 },
  );
  expect(doc.frame!.snapshot.tracks).toHaveLength(4);

  await doc.changeCode(
    doc.view.revision,
    entry,
    doc.view.files.find((f) => f.path === entry)!.text.replace("pitch: 62", "pitch: 67"),
  );
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  expect(doc.frame!.snapshot.patterns.some((p) => p.notes.some((n) => n.pitch === 67))).toBe(true);

  await doc.save(doc.view.revision);
  const saved = await readFile(entry, "utf8");
  expect(await prettier.check(saved, { filepath: entry })).toBe(true);
  const expected = doc.frame!.snapshot;
  doc.close();
  const reopened = await ProjectDocument.open({ entry, projectRoot: root });
  cleanups.push(async () => reopened.close());
  expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
  expect({ ...reopened.frame!.snapshot, revision: "0" }).toEqual({ ...expected, revision: "0" });
}, 30_000);
