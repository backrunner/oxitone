import ts from "typescript";
import { patchLiterals, staticFields, type TextPatch } from "./literal-patches.js";
import type { LiteralNote } from "./note-list.js";

/** Numeric and structural patches can change all subsequent offsets. The start of
 * the options object is unchanged. Parse only when an edit reverses a stable tie. */
function updatedArray(text: string, argument: ts.Expression) {
  const start = argument.getStart();
  const file = ts.createSourceFile(argument.getSourceFile().fileName, text, ts.ScriptTarget.Latest, true);
  const find = (node: ts.Node): ts.ArrayLiteralExpression | undefined => {
    if (node.pos > start || node.end <= start) return;
    if (ts.isObjectLiteralExpression(node) && node.getStart(file) === start) {
      const notes = staticFields(node)?.get("notes");
      return notes && ts.isArrayLiteralExpression(notes) ? notes : undefined;
    }
    return ts.forEachChild(node, find);
  };
  return find(file);
}

/** A trailing same-line comment belongs to the preceding note. Comments on a
 * separate line travel with the following note. Keep separators at their slots. */
function noteSpans(text: string, array: ts.ArrayLiteralExpression) {
  const list = array.getChildren().find((node) => node.kind === ts.SyntaxKind.SyntaxList);
  const commas = list?.getChildren().filter((node) => node.kind === ts.SyntaxKind.CommaToken);
  if (!commas || commas.length !== array.elements.length - (array.elements.hasTrailingComma ? 0 : 1)) return;
  let previous = array.getStart() + 1;
  return array.elements.map((node, i) => {
    const comma = commas[i];
    const first = node.getStart();
    const gap = text.slice(previous, first);
    const start = previous + gap.length - gap.trimStart().length;
    const content = text.slice(start, comma?.getStart() ?? node.end);
    const delimiter = comma?.end ?? node.end;
    const next = array.elements[i + 1]?.getStart() ?? array.end - 1;
    const comment = ts.getTrailingCommentRanges(text, delimiter)?.at(-1);
    const trailing = comment && comment.end <= next && /[\r\n]/.test(text.slice(comment.end, next));
    const end = trailing ? comment.end : delimiter;
    previous = end;
    return {
      start,
      end,
      content,
      comma: comma ? "," : "",
      suffix: text.slice(delimiter, end),
      lineComment: trailing && comment.kind === ts.SyntaxKind.SingleLineCommentTrivia,
    };
  });
}

/** Swap only the tied slots whose source order now disagrees with Pattern.edit.
 * The remaining text, including unrelated notes between them, stays in place. */
export function restoreTieOrder(
  text: string,
  argument: ts.Expression,
  notes: LiteralNote[],
  order: number[],
  outputs: readonly { note: LiteralNote }[],
): string | undefined {
  if (order.every((index, i) => notes[index] === outputs[i]!.note)) return text;
  const array = updatedArray(text, argument);
  if (!array || array.elements.length !== notes.length) return;
  const spans = noteSpans(text, array);
  if (!spans) return;
  const positions = new Map(notes.map((note, index) => [note, index]));
  if (positions.size !== notes.length) return;
  const changes: TextPatch[] = [];
  for (const [i, index] of order.entries()) {
    const wanted = outputs[i]!.note;
    const from = positions.get(wanted);
    if (from === index) continue;
    const actual = notes[index]!;
    if (from === undefined || actual.start !== wanted.start || (actual.voice ?? 0) !== (wanted.voice ?? 0)) return;
    const target = spans[index]!,
      source = spans[from]!;
    let replacement = source.content + target.comma + source.suffix;
    if (source.lineComment && !/^[\t ]*[\r\n]/.test(text.slice(target.end))) {
      replacement += text.includes("\r\n") ? "\r\n" : "\n";
    }
    changes.push({ start: target.start, end: target.end, text: replacement });
  }
  return patchLiterals(text, [], changes);
}
