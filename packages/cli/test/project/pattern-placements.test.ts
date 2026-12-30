import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { createProject } from "../../src/project-cmd/init.js";
import { ProjectDocument } from "../../src/source/index.js";
import { indexPatternUsage, localPlacements } from "../../src/source/eval/pattern-placements.js";
import type { SourceSite } from "../../src/source/plugins/project-instrument.js";

it("counts each parent clip once per part source without offering a parent as a direct placement", () => {
  const usage = indexPatternUsage({
    patterns: [
      { id: "keys" },
      { id: "pad" },
      { id: "duet", parts: [{ patternId: "keys" }, { patternId: "pad" }, { patternId: "keys" }] },
      { id: "unplaced", parts: [{ patternId: "keys" }] },
    ],
    patternClips: [
      { id: "one", patternId: "duet" },
      { id: "two", patternId: "keys" },
      { id: "three", patternId: "duet" },
      { id: "four", patternId: "keys" },
    ],
  });
  expect(usage.get("duet")).toEqual({ references: 2, clips: ["one", "three"] });
  expect(usage.get("keys")).toEqual({ references: 4, clips: ["two", "four"] });
  expect(usage.get("pad")).toEqual({ references: 2, clips: [] });
  expect(usage.get("unplaced")).toEqual({ references: 0, clips: [] });
});

it("resolves local clips by file, range and identity in first capture order", () => {
  const site = (fileName: string, start: number, end: number): SourceSite => ({
    fileName,
    handle: "x",
    scope: "reference",
    label: "melody",
    anchor: { start, end, expression: "melody", sourceHash: "hash" },
  });
  const usage = indexPatternUsage({
    patterns: [{ id: "A" }, { id: "B" }],
    patternClips: ["1", "2", "3", "4", "5"].map((id) => ({ id, patternId: id === "4" ? "B" : "A" })),
  });
  const lookup = localPlacements(
    usage,
    new Map([
      ["outer", site("a.ts", 10, 100)],
      ["inner", site("a.ts", 12, 18)],
      ["other", site("b.ts", 10, 100)],
      ["past", site("a.ts", 11, 15)],
    ]),
    [
      { handle: "other", clipId: "1" },
      { handle: "outer", clipId: "3" },
      { handle: "inner", clipId: "2" },
      { handle: "inner", clipId: "3" },
      { handle: "inner", clipId: "4" },
      { handle: "missing", clipId: "1" },
      { handle: "past", clipId: "5" },
      { handle: "outer", clipId: "unplaced" },
    ],
  );
  expect(lookup("A", site("a.ts", 12, 18))).toEqual(["3", "2"]);
  expect(lookup("A", site("b.ts", 12, 18))).toEqual(["1"]);
  expect(lookup("B", site("a.ts", 12, 18))).toEqual(["4"]);
  expect(lookup("B", site("a.ts", 11, 17))).toEqual([]);
});

it("edits the second of two identical module sites and rebuilds local references on undo, redo and reopen", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-shared-module-"));
  let doc: ProjectDocument | undefined;
  try {
    await createProject(dir);
    const entry = join(dir, "src/song.ts");
    const starter = await readFile(entry, "utf8");
    const module = (bar: number) => `export function place(track, melody) { track.add(melody).at({ bar: ${bar} }); }\n`;
    await writeFile(join(dir, "src/first.ts"), module(1));
    await writeFile(join(dir, "src/other.ts"), module(2));
    await writeFile(
      entry,
      [
        'import { place as first } from "./first.js";',
        'import { place as other } from "./other.js";',
        starter.slice(0, starter.indexOf("project.addTrack")),
        'const track = project.addTrack("Melody").use(keys);',
        "first(track, melody);",
        "other(track, melody);",
        "export default project;",
      ].join("\n"),
    );
    doc = await ProjectDocument.open({ entry: dir });
    const view = doc.view;
    expect(view.status, view.diagnostic?.message).toBe("ready");
    const [first, other] = doc.frame!.snapshot.patternClips;
    const sites = view.sites.filter((s) => s.scope === "reference" && s.placements.length === 1);
    const left = sites.find((s) => s.fileName.endsWith("/first.ts"))!;
    const right = sites.find((s) => s.fileName.endsWith("/other.ts"))!;
    expect(left.start).toBe(right.start);
    expect(left.placements).toEqual([first!.id]);
    expect(right.placements).toEqual([other!.id]);
    expect(right.references).toBe(2);
    const { select, note } = right.outputs[0]!;
    await doc.edit(view.revision, right.handle, [{ select, expect: note, set: { pitch: 63 } }], other!.id);
    const pitches = () => {
      const { patterns, patternClips } = doc!.frame!.snapshot;
      return patternClips.map((c) => patterns.find((p) => p.id === c.patternId)!.notes[0]!.pitch);
    };
    expect(pitches()).toEqual([60, 63]);
    await doc.undo(doc.view.revision);
    expect(pitches()).toEqual([60, 60]);
    await doc.redo(doc.view.revision);
    expect(pitches()).toEqual([60, 63]);
    await doc.save(doc.view.revision);
    doc.close();
    doc = await ProjectDocument.open({ entry: dir });
    expect(pitches()).toEqual([60, 63]);
    expect(await readFile(join(dir, "src/first.ts"), "utf8")).toBe(module(1));
    expect(await readFile(join(dir, "src/other.ts"), "utf8")).toContain("melody.edit(");
  } finally {
    doc?.close();
    await rm(dir, { recursive: true, force: true });
  }
}, 60_000);
