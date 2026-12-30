import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { arrangementSingleEditSchema, documentRequestSchema, projectEditSchema } from "../../src/index.js";

it("limits both types of send to the range supported by the engine", () => {
  for (const send of [
    { kind: "busMasterSend", index: 0 },
    { kind: "busSend", index: 0, destinationIndex: 1 },
  ]) {
    for (const ratio of [0, 0.35, 1]) {
      expect(projectEditSchema.parse({ ...send, ratio })).toEqual({ ...send, ratio });
    }
    for (const ratio of [-0.01, 1.001, 2]) {
      expect(projectEditSchema.safeParse({ ...send, ratio }).success).toBe(false);
    }
  }
});

const fixture = JSON.parse(
  readFileSync(
    join(
      dirname(fileURLToPath(import.meta.url)),
      "..",
      "..",
      "..",
      "..",
      "schemas",
      "fixtures",
      "document-requests.json",
    ),
    "utf8",
  ),
) as { requests: unknown[] };

it("accepts every GPUI-serialized document operation shape without dropping fields", () => {
  const parsed = fixture.requests.map((request) => documentRequestSchema.parse(request));
  // Object schemas strip unknown keys, so equality proves every emitted field is part of the contract.
  expect(parsed).toEqual(fixture.requests);
  expect(new Set(parsed.map((request) => request.requestId)).size).toBe(parsed.length);
  const kinds = new Set(parsed.map((request) => request.operation.kind));
  for (const kind of documentRequestSchema.shape.operation.options.map((option) => option.shape.kind.value))
    expect(kinds, `fixture covers ${kind}`).toContain(kind);
  const actions = new Set(
    parsed.flatMap((request) =>
      request.operation.kind !== "arrangement"
        ? []
        : request.operation.edit.action === "batch"
          ? request.operation.edit.edits.map((edit) => edit.action)
          : [request.operation.edit.action],
    ),
  );
  for (const option of arrangementSingleEditSchema.options)
    expect(actions, `fixture covers ${option.shape.action.value}`).toContain(option.shape.action.value);
});
