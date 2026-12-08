import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const dirs: string[] = [];
afterEach(async () => {
  while (dirs.length) await rm(dirs.pop()!, { recursive: true, force: true });
});

describe("tsconfig paths alias resolution and AST instrumentation cache", () => {
  it("resolves tsconfig.json paths aliases for saved and unsaved draft modules", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-tsconfig-paths-"));
    dirs.push(root);
    await mkdir(join(root, "src/parts"), { recursive: true });
    await writeFile(
      join(root, "tsconfig.json"),
      JSON.stringify(
        {
          compilerOptions: {
            baseUrl: ".",
            paths: {
              "@parts/*": ["./src/parts/*"],
            },
          },
        },
        null,
        2,
      ),
    );
    await writeFile(
      join(root, "src/parts/lead.ts"),
      `import { Pattern } from "@oxitone/core";\nexport const lead = new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] });\n`,
    );
    const entry = join(root, "src/song.ts");
    await writeFile(
      entry,
      `import { Project } from "@oxitone/core";\nimport { lead } from "@parts/lead.js";\nexport default function () {\n  const p = new Project({ name: "Aliased" });\n  const ch = p.addChannel();\n  p.addTrack("Lead").use(ch).pattern(lead).at({ bar: 1 });\n  return p;\n}\n`,
    );

    const doc = await ProjectDocument.open({ entry, projectRoot: root, sourceRoots: [join(root, "src")] });
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
    expect(doc.frame?.snapshot.patterns[0]?.notes[0]?.pitch).toBe(60);

    // Create an unsaved draft module imported via tsconfig paths alias before Save.
    await doc.createFile(doc.view.revision, "src/parts/tempo.ts", "export const BPM = 132;\n");
    await doc.changeCode(
      doc.view.revision,
      entry,
      `import { Project } from "@oxitone/core";\nimport { lead } from "@parts/lead.js";\nimport { BPM } from "@parts/tempo.js";\nexport default function () {\n  const p = new Project({ name: "Aliased" }).setTempo(BPM);\n  const ch = p.addChannel();\n  p.addTrack("Lead").use(ch).pattern(lead).at({ bar: 1 });\n  return p;\n}\n`,
    );
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
    expect(doc.frame?.snapshot.tempoMap[0]?.bpm).toBe(132);

    // Edit note inside the aliased module and verify AST rewrite works cleanly.
    const site = doc.view.sites[0]!;
    await doc.edit(doc.view.revision, site.handle, [{ select: site.outputs[0]!.select, set: { pitch: 67 } }]);
    expect(doc.frame?.snapshot.patterns[0]?.notes[0]?.pitch).toBe(67);
    doc.close();
  });
});
