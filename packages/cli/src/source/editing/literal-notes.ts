import ts from "typescript";
import type { Pattern } from "@oxitone/core";
import { canonicalEncode } from "@oxitone/protocol";
import { readLiteral } from "../syntax/literals.js";
import { patchLiterals, staticFields, type ScalarPatch } from "./literal-patches.js";
import { changeNoteList, type LiteralNote } from "./note-list.js";
import { restoreTieOrder } from "./note-ties.js";

type Position = Pick<Pattern["outputs"][number]["note"], "start" | "voice">;

export function patternOptions(pattern: Pattern) {
  return {
    lengthBeats: pattern.lengthBeats,
    ...(pattern.name === undefined ? {} : { name: pattern.name }),
    notes: pattern.notes,
  };
}

/** A new literal assigns fresh origins. Probabilistic notes must keep their previous draw identity. */
export function preservesDraws(before: Pattern, after: Pattern) {
  return [before, after].every((pattern) => pattern.notes.every((n) => n.chance === undefined || n.chance === 1));
}

function orderOf(notes: readonly Position[]): number[] {
  return notes
    .map((_, i) => i)
    .sort((a, b) => {
      const left = notes[a]!;
      const right = notes[b]!;
      return left.start - right.start || (left.voice ?? 0) - (right.voice ?? 0);
    });
}

/** Pattern orders by start and voice, with stable ties. Prove the entire options object
 * still matches the capture before mapping each event back to its authored array slot. */
export function literalOrder(argument: ts.Expression, expected: unknown): number[] | undefined {
  try {
    const authored = readLiteral(argument);
    if (!authored || typeof authored !== "object") return;
    const notes: unknown = Reflect.get(authored, "notes");
    if (!Array.isArray(notes)) return;
    const order = orderOf(notes);
    const ordered = { ...authored, notes: order.map((index) => notes[index]) };
    if (canonicalEncode(ordered) === canonicalEncode(expected)) return order;
  } catch {
    // Dynamic arguments and ambiguous syntax stay at the original edit boundary.
  }
}

/** Preserve whitespace, quotes and per-note comments even when a drag crosses another note.
 * Use the pre-edit origin (including occurrence), never the new chronological position. */
export function patchNoteValues(
  text: string,
  argument: ts.Expression,
  order: readonly number[],
  before: Pattern,
  after: Pattern,
): string | undefined {
  const options = staticFields(argument);
  const notes = options?.get("notes");
  if (!notes || !ts.isArrayLiteralExpression(notes) || notes.elements.length !== order.length) return;
  const originals = new Map(before.outputs.map((event, i) => [canonicalEncode(event.origin), order[i]!]));
  const patches: ScalarPatch[] = [];
  if (before.lengthBeats !== after.lengthBeats) {
    const node = options?.get("lengthBeats");
    if (!node || !ts.isNumericLiteral(node)) return;
    patches.push({ node, value: after.lengthBeats });
  }
  const slots = new Array<LiteralNote | undefined>(order.length);
  const added: LiteralNote[] = [];
  for (const { origin, note } of after.outputs) {
    if (origin.kind === "insert") {
      added.push(note);
      continue;
    }
    const index = originals.get(canonicalEncode(origin));
    if (index === undefined || slots[index]) return;
    slots[index] = note;
    const fields = staticFields(notes.elements[index]!);
    if (!fields) return;
    const values = Object.entries(note).filter(([, value]) => value !== undefined);
    if (fields.size !== values.length) return;
    for (const [key, value] of values) {
      const node = fields.get(key);
      if (!node) return;
      const original = readLiteral(node);
      if (Array.isArray(value) && canonicalEncode(value) === canonicalEncode(original)) continue;
      if (value === original) continue;
      if (typeof value !== "number" || !ts.isNumericLiteral(node)) return;
      patches.push({ node, value });
    }
  }
  // When two notes land at the same time and voice, preserve the engine's tie order.
  const result = slots.filter((note) => note !== undefined).concat(added);
  const changes = !added.length && result.length === slots.length ? [] : changeNoteList(text, notes, slots, added);
  if (!changes) return;
  const edited = patchLiterals(text, patches, changes);
  return restoreTieOrder(edited, argument, result, orderOf(result), after.outputs);
}
