import ts from "typescript";

export type ScalarPatch = { node: ts.Expression; value: number | boolean };
export type TextPatch = { start: number; end: number; text: string };

/** Named initializers only. A spread or computed key could replace an earlier value. */
export function staticFields(object: ts.Expression): Map<string, ts.Expression> | undefined {
  if (!ts.isObjectLiteralExpression(object)) return;
  const fields = new Map<string, ts.Expression>();
  for (const member of object.properties) {
    if (!ts.isPropertyAssignment(member) || !(ts.isIdentifier(member.name) || ts.isStringLiteral(member.name))) return;
    if (fields.has(member.name.text)) return;
    fields.set(member.name.text, member.initializer);
  }
  return fields;
}

/** Splice distinct, verified tokens once. Leading trivia belongs to the author. */
export function patchLiterals(text: string, values: ScalarPatch[], changes: TextPatch[] = []): string {
  const patches = changes.concat(
    values.map(({ node, value }) => ({ start: node.getStart(), end: node.end, text: JSON.stringify(value) })),
  );
  const pieces: string[] = [];
  let end = 0;
  for (const patch of patches.sort((a, b) => a.start - b.start || a.end - b.end)) {
    if (patch.start < end) throw new Error("overlapping source edits");
    pieces.push(text.slice(end, patch.start), patch.text);
    end = patch.end;
  }
  pieces.push(text.slice(end));
  return pieces.join("");
}
