import ts from "typescript";
import { expect, it } from "vitest";
import { Pattern } from "@oxitone/core";
import type { NoteEdit } from "@oxitone/protocol";
import { anchorPatternExpression, writeLiteralPatternEdit } from "../../src/source/index.js";
import { readLiteral } from "../../src/source/syntax/literals.js";

const header = 'import { Pattern } from "oxitone";\nexport default ';
const note = (pitch: number) => ({ pitch, start: 0, duration: 1, velocity: 0.7 });
const insert: NoteEdit = { insert: { ...note(80), tags: ["🎵", "// not a comment"] } };

function parse(text: string) {
  const file = ts.createSourceFile("song.ts", text, ts.ScriptTarget.Latest, true);
  const expression = (file.statements[1] as ts.ExportAssignment).expression as ts.NewExpression;
  const options = readLiteral(expression.arguments![0]!) as ConstructorParameters<typeof Pattern>[0];
  return new Pattern(options);
}

function edit(input: string, operations: (pattern: Pattern) => NoteEdit[]) {
  const fileName = "song.ts";
  const text = header + "new Pattern({ lengthBeats: 4, notes: [" + input + "] });";
  const pattern = parse(text);
  const edits = operations(pattern);
  const result = writeLiteralPatternEdit({
    fileName,
    text,
    anchor: anchorPatternExpression(fileName, text, header.length, text.length - 1),
    source: pattern.toSource(),
    operations: edits,
  })!;
  expect(result).toBeDefined();
  expect(result.text).not.toContain(".edit(");
  expect(parse(result.text).notes).toEqual(pattern.edit(edits).notes);
  expect(result.anchor.expression).toBe(result.text.slice(header.length, -1));
  return result.text;
}

it("handles every removal subset with or without a trailing comma, together with drags and a tied insert", () => {
  const values = [60, 62, 64].map((pitch) => JSON.stringify(note(pitch))).join(", ");
  for (const trailing of ["", ","]) {
    for (let mask = 1; mask <= 7; mask++) {
      const remove = (p: Pattern): NoteEdit[] =>
        p.outputs.map(({ select, note }, i) =>
          mask & (1 << i)
            ? { select, expect: { pitch: note.pitch }, remove: true }
            : { select, set: { pitch: note.pitch - 1 } },
        );
      edit(values + trailing, remove);
      edit(values + trailing, (p) => [...remove(p), insert, insert]);
    }
  }
});

it("can add the first note to an empty list and append after an inline comment", () => {
  for (const values of ["", "/* first */", "\n    // first\n  ", JSON.stringify(note(62)) + " // last\n  "]) {
    const output = edit(values, () => [insert]);
    expect(output).toContain("pitch: 80");
    if (values) expect(output).toContain(values.includes("// last") ? "// last" : values.trim());
  }
});

it("moves only the tied objects and their comments, keeping the last comma style", () => {
  for (const trailing of ["", ","]) {
    const lead = "{ pitch: /* lead 🎵 */ 60, start: 2.5, duration: 1, velocity: 0.7 }";
    const middle = JSON.stringify({ ...note(67), start: 1 });
    const tail = JSON.stringify({ ...note(64), start: 2 });
    const input = [
      "",
      "    // first",
      "    " + lead + ", // melody",
      "    " + middle + ",",
      "    /* low */ " + tail + trailing,
      "  ",
    ].join("\r\n");
    const result = edit(input, (p) => [{ select: p.outputs.at(-1)!.select, set: { start: 2 } }]);
    const expected = [
      "",
      "    /* low */ " + tail + ",",
      "    " + middle + ",",
      "    // first",
      "    " + lead.replace("2.5", "2") + trailing + " // melody",
      "  ",
    ].join("\r\n");
    expect(result).toContain("notes: [" + expected + "]");
  }
});

it("keeps a line comment from swallowing an inline neighbor after a tie, removal and insert", () => {
  const item = (pitch: number, start: number) => JSON.stringify({ ...note(pitch), start });
  const input = item(60, 2) + ", " + item(64, 1) + ", // tied\n" + item(67, 0) + ", " + item(70, 3);
  const result = edit(input, (p) => [
    { select: p.outputs[2]!.select, set: { start: 1 } },
    { select: p.outputs[3]!.select, remove: true },
    insert,
  ]);
  expect(result).toContain(item(64, 1) + ", // tied\n");
  expect(result).toContain(item(60, 1));
});

it("keeps line comments and a second voice in place for all three-note tie orders and a duplicate insert", () => {
  for (const first of [0, 1, 2]) {
    for (const second of [0, 1, 2]) {
      if (first === second) continue;
      const starts = [first, second, 3 - first - second];
      const voices = starts.map((start, i) => ({ ...note(60 + i), start, voice: 1 }));
      const other = { ...note(72), start: 1, voice: 2 };
      voices.splice(1, 0, other);
      const input = voices.map((n) => "\n    " + JSON.stringify(n) + ", // part " + n.pitch).join("") + "\n  ";
      const result = edit(input, (p) => [
        ...p.outputs.filter(({ note }) => note.voice === 1).map(({ select }) => ({ select, set: { start: 1 } })),
        { insert: { ...note(60), start: 1, voice: 1 } },
      ]);
      for (const n of voices) {
        expect(result.split("// part " + n.pitch)).toHaveLength(2);
        expect(result).toContain(JSON.stringify({ ...n, start: 1 }) + ", // part " + n.pitch);
      }
      expect(result.slice(header.length).split("\n")[2]).toBe("    " + JSON.stringify(other) + ", // part 72");
    }
  }
});

it("keeps CRLF and comments on an object, before the separator and after the last note", () => {
  const input = [
    "",
    "    { pitch: /* root */ 60, start: 0, duration: 1, velocity: 0.7 } /* before comma */,",
    "    { pitch: 65, // middle",
    '      start: 0, duration: 1, velocity: 0.7, tags: ["// discarded"] },',
    "    " + JSON.stringify(note(68)) + " // hold",
    "  ",
  ].join("\r\n");
  const output = edit(input, (pattern) => [
    ...pattern.outputs.slice(0, 2).map(({ select }) => ({ select, remove: true as const })),
    insert,
    { insert: note(84) },
  ]);
  expect(output.slice(header.length)).not.toMatch(/(?<!\r)\n/);
  for (const comment of ["/* root */", "/* before comma */", "// middle", "// hold"]) {
    expect(output.split(comment)).toHaveLength(2);
  }
  expect(output).not.toContain("// discarded");
});
