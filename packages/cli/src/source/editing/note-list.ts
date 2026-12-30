import ts from "typescript";
import type { Pattern } from "@oxitone/core";
import { formatSourceExpression, reindentEmitted, sourceFormatOptions } from "../syntax/format.js";
import { literal } from "../syntax/literals.js";
import type { TextPatch } from "./literal-patches.js";

export type LiteralNote = Pattern["outputs"][number]["note"];

function lineStart(text: string, offset: number) {
  return text.lastIndexOf("\n", offset - 1) + 1;
}

function indentAt(text: string, offset: number) {
  return text.slice(lineStart(text, offset), offset).match(/^[\t ]*/)?.[0] ?? "";
}

/** Comments inside a removed note survive as array trivia. Quoted tags are data. */
function commentsOf(node: ts.Expression, separator: string): string {
  const source = node.getText();
  if (!source.includes("/")) return "";
  const scanner = ts.createScanner(ts.ScriptTarget.Latest, false, ts.LanguageVariant.Standard, source);
  const comments: string[] = [];
  let line = false;
  for (let kind = scanner.scan(); kind !== ts.SyntaxKind.EndOfFileToken; kind = scanner.scan()) {
    if (kind !== ts.SyntaxKind.SingleLineCommentTrivia && kind !== ts.SyntaxKind.MultiLineCommentTrivia) continue;
    line = kind === ts.SyntaxKind.SingleLineCommentTrivia;
    comments.push(scanner.getTokenText());
  }
  return comments.join(separator) + (line ? separator : "");
}

function removeNote(text: string, node: ts.Expression, comma: ts.Node | undefined, newline: string): TextPatch[] {
  const start = node.getStart();
  const comments = commentsOf(node, newline + indentAt(text, start));
  const removal = { start, end: node.end, text: comments };
  if (comma) {
    const from = comma.getStart();
    // Do not consume a comment between the object and its delimiter.
    if (text.slice(node.end, from).trim()) return [removal, { start: from, end: comma.end, text: "" }];
    removal.end = comma.end;
  }
  const line = lineStart(text, start);
  const end = text.indexOf("\n", removal.end);
  if (!comments && end !== -1 && !text.slice(line, start).trim() && !text.slice(removal.end, end).trim())
    return [{ start: line, end: end + 1, text: "" }];
  return [removal];
}

/** Keep authored positions intact. New events follow the existing notes, as in Pattern.edit.
 * Format just the inserted objects as a batch, respecting CRLF and the array's trailing comma. */
function appendNotes(text: string, array: ts.ArrayLiteralExpression, added: LiteralNote[], newline: string) {
  const file = array.getSourceFile();
  const closing = array.end - 1;
  const line = lineStart(text, closing);
  const ownLine = !text.slice(line, closing).trim();
  const indent = indentAt(text, closing);
  const value = ts.factory.createArrayLiteralExpression(added.map(literal), true);
  const printed = ts.createPrinter().printNode(ts.EmitHint.Expression, value, file);
  const formatted = formatSourceExpression(file.fileName, text, printed, indent);
  if (!formatted.startsWith("[") || !formatted.endsWith("]")) return;
  const inner = reindentEmitted(file.fileName, formatted, newline, indent).slice(1, -1);
  const leading = inner.match(/^\s*/)?.[0].split("\n").at(-1) ?? "";
  const first = array.elements[0];
  const existing = first && indentAt(text, first.getStart());
  if (!first && !ownLine && !text.slice(array.getStart() + 1, closing).trim()) {
    // Start an empty list on its own lines so later draws never grow a single long row.
    const style = sourceFormatOptions(file.fileName, text);
    const child = indent + (style.useTabs ? "\t" : " ".repeat(style.tabWidth ?? 2));
    const items = inner.trim().replace(/,$/, "") + (style.trailingComma === "none" ? "" : ",");
    return { start: array.getStart() + 1, end: closing, text: newline + child + items + newline + indent };
  }
  const childIndent = existing && existing.length > indent.length ? existing : leading || indent + "  ";
  const items = inner.trim().replace(/,$/, "") + (array.elements.hasTrailingComma ? "," : "");
  const offset = ownLine ? line : closing;
  const padding = array.elements.length && !/\s/.test(text[closing - 1]!) ? " " : "";
  return { start: offset, end: offset, text: ownLine ? childIndent + items + newline : padding + items };
}

export function changeNoteList(
  text: string,
  array: ts.ArrayLiteralExpression,
  slots: (LiteralNote | undefined)[],
  added: LiteralNote[],
): TextPatch[] | undefined {
  const newline = text.includes("\r\n") ? "\r\n" : "\n";
  const elements = array.elements;
  const list = array.getChildren().find((node) => node.kind === ts.SyntaxKind.SyntaxList);
  const commas = list?.getChildren().filter((node) => node.kind === ts.SyntaxKind.CommaToken);
  if (!commas || commas.length !== Math.max(0, elements.length - (elements.hasTrailingComma ? 0 : 1))) return;
  const changes: TextPatch[] = [];
  let last = -1;
  for (let i = 0; i < elements.length; i++) {
    if (slots[i]) last = i;
    else changes.push(...removeNote(text, elements[i]!, commas[i], newline));
  }
  if (added.length) {
    if (last >= 0 && !commas[last]) {
      const end = elements[last]!.end;
      changes.push({ start: end, end, text: "," });
    }
    const append = appendNotes(text, array, added, newline);
    if (!append) return;
    changes.push(append);
  } else if (last >= 0 && !elements.hasTrailingComma && commas[last]) {
    const comma = commas[last]!;
    changes.push({ start: comma.getStart(), end: comma.end, text: "" });
  }
  return changes;
}
