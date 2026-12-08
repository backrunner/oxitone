import { expect, it } from "vitest";
import { parsePreviewResponse } from "../../src/preview/response.js";

const state = {
  protocolVersion: "1.0",
  type: "state",
  revision: "1",
  seenRevision: "1",
  cursor: "0",
  audibleFrame: "0",
  playing: false,
  xruns: 0,
  pluginFaults: 0,
  tracks: 1,
  patterns: 1,
  documentProtocolVersion: "2.0",
};

it("keeps a valid native reply when one reverse document request is malformed", () => {
  const valid = {
    documentProtocolVersion: "2.0",
    sessionId: "session",
    requestId: "stream/gpui/1",
    baseRevision: 0,
    operation: { kind: "save" },
  };
  const invalid = { ...valid, requestId: "stream/gpui/2", operation: { kind: "project", edit: { kind: "tempo" } } };
  const parsed = parsePreviewResponse({ ...state, documentRequests: [valid, invalid] });
  expect(parsed.response).toMatchObject({ type: "state", documentProtocolVersion: "2.0" });
  expect(parsed.documentRequests).toEqual([valid, invalid]);
  expect(parsePreviewResponse(state).documentRequests).toEqual([]);
});

it("still rejects malformed envelopes and unbounded request batches", () => {
  expect(() => parsePreviewResponse({ ...state, xruns: -1, documentRequests: [] })).toThrow();
  expect(() => parsePreviewResponse({ ...state, documentRequests: Array.from({ length: 65 }, () => ({})) })).toThrow();
  expect(() => parsePreviewResponse({ ...state, documentRequests: {} })).toThrow();
  expect(() =>
    parsePreviewResponse({
      protocolVersion: "1.0",
      type: "vst3Instances",
      snapshotRevision: "1",
      inventory: {},
      documentRequests: [],
    }),
  ).toThrow();
});
