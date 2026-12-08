import { mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const dirs: string[] = [];
afterEach(async () => {
  while (dirs.length) await rm(dirs.pop()!, { recursive: true, force: true });
});

describe("ProjectDocument file lifecycle (createDirectory, renameFile, deleteFile)", () => {
  it("creates directories, renames and deletes source modules with Undo/Redo and Journal v2 Save", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-file-lifecycle-"));
    dirs.push(root);
    const entry = join(root, "song.ts");
    const helper = join(root, "helper.ts");
    await writeFile(helper, "export const TEMPO = 124;\n");
    await writeFile(
      entry,
      `import { Project } from "@oxitone/core";\nimport { TEMPO } from "./helper.js";\nexport default function () {\n  return new Project().setTempo(TEMPO);\n}\n`,
    );

    const doc = await ProjectDocument.open({ entry, projectRoot: root });
    expect(doc.view.status).toBe("ready");

    await doc.createDirectory(doc.view.revision, "parts/lead");
    expect((await stat(join(root, "parts/lead"))).isDirectory()).toBe(true);

    // Rename helper.ts -> parts/lead/tempo.ts and update import in song.ts.
    await doc.renameFile(doc.view.revision, "helper.ts", "parts/lead/tempo.ts");
    expect(doc.view.files.some((f) => f.path.endsWith("parts/lead/tempo.ts"))).toBe(true);
    expect(doc.view.files.some((f) => f.path.endsWith("helper.ts"))).toBe(false);

    await doc.changeCode(
      doc.view.revision,
      entry,
      `import { Project } from "@oxitone/core";\nimport { TEMPO } from "./parts/lead/tempo.js";\nexport default function () {\n  return new Project().setTempo(TEMPO);\n}\n`,
    );
    expect(doc.view.status).toBe("ready");
    expect(doc.frame?.snapshot.tempoMap[0]?.bpm).toBe(124);

    // Undo and redo preserve renamed file cleanly before Save.
    await doc.undo(doc.view.revision);
    await doc.undo(doc.view.revision);
    expect(doc.view.files.some((f) => f.path.endsWith("helper.ts"))).toBe(true);
    await doc.redo(doc.view.revision);
    await doc.redo(doc.view.revision);
    expect(doc.view.status).toBe("ready");

    // Save publishes creation + deletion + entry rewrite atomically via Journal v2.
    await doc.save(doc.view.revision);
    expect(doc.view.modified).toBe(false);
    await expect(stat(helper)).rejects.toThrow();
    expect(await readFile(join(root, "parts/lead/tempo.ts"), "utf8")).toContain("TEMPO = 124");

    // Create and delete an unused scratch module, then Save.
    await doc.createFile(doc.view.revision, "parts/lead/unused.ts", "export const X = 1;\n");
    await doc.save(doc.view.revision);
    expect((await stat(join(root, "parts/lead/unused.ts"))).isFile()).toBe(true);
    await doc.deleteFile(doc.view.revision, "parts/lead/unused.ts");
    await doc.save(doc.view.revision);
    await expect(stat(join(root, "parts/lead/unused.ts"))).rejects.toThrow();

    // Entry file cannot be renamed or deleted.
    await expect(doc.deleteFile(doc.view.revision, "song.ts")).rejects.toThrow(/entry/);
    await expect(doc.renameFile(doc.view.revision, "song.ts", "other.ts")).rejects.toThrow(/entry/);
    doc.close();
  });
});
