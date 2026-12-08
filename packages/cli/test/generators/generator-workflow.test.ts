import { readFile } from "node:fs/promises";
import { afterEach, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";
import { DocumentDispatcher } from "../../src/source/document/document-dispatch.js";
import { createDawFixture, waitFor } from "./helpers/workflow-fixture.js";

const cleanup: (() => Promise<unknown>)[] = [];

afterEach(async () => {
  while (cleanup.length > 0) {
    await cleanup.pop()!();
  }
});

it("runs MCP audio generation with reference bounce, stem splitting, and cancellation", async () => {
  const { root, entry, doc, mcpServer } = await createDawFixture(cleanup);
  const dispatcher = new DocumentDispatcher(doc);
  expect(doc.view.generators).toEqual([]);

  await doc.generatorCommand(0, {
    kind: "addMcp",
    server: {
      generatorId: "test.suno",
      displayName: "Test Suno",
      vendor: "Test",
      transport: { kind: "stdio", command: process.execPath, args: [mcpServer] },
    },
  });
  await doc.generatorCommand(0, { kind: "inspect", generator: "user:test.suno" });
  const mcpEntry = doc.view.generators!.find((g) => g.handle === "user:test.suno")!;
  expect(mcpEntry.status).toBe("ready");
  expect(mcpEntry.actions.map((a) => [a.id, a.kind])).toEqual([
    ["suno_generate", "generateAudio"],
    ["split_stems", "transformAudio"],
    ["slow_wait", "generateAudio"],
  ]);

  await doc.generatorCommand(0, {
    kind: "run",
    generator: "user:test.suno",
    actionId: "suno_generate",
    values: { prompt: "lush pad" },
    startBeat: 4,
    durationBeats: 8,
    referenceAudio: true,
  });
  const take = await waitFor(() => doc.view.generatorTakes?.find((a) => a.kind === "audioTake"));
  expect(take.label).toBe("Pad-125");

  await doc.generatorCommand(0, {
    kind: "commit",
    artifactId: take.id,
    startBeat: 4,
    durationBeats: 8,
    fitMode: "stretch",
  });
  expect(doc.frame!.snapshot.tracks).toHaveLength(2);
  expect(doc.frame!.snapshot.sampleClips[0]).toMatchObject({
    tempoSync: "stretch",
    startBeat: { numerator: 4, denominator: 1 },
    durationBeats: { numerator: 8, denominator: 1 },
  });

  // Transform committed clip into multi-track stems and mute original clip atomically.
  await doc.generatorCommand(1, {
    kind: "run",
    generator: "user:test.suno",
    actionId: "split_stems",
    values: { mode: "2-stem" },
    startBeat: 4,
    durationBeats: 8,
    sourceClip: { sample: 0, clip: 0 },
  });
  const stems = await waitFor(() => doc.view.generatorTakes?.find((a) => a.kind === "audioStems"));
  await doc.generatorCommand(1, {
    kind: "commit",
    artifactId: stems.id,
    startBeat: 4,
    durationBeats: 8,
    fitMode: "stretch",
    muteSourceClip: true,
  });
  expect(doc.frame!.snapshot.tracks).toHaveLength(4);
  expect(doc.frame!.snapshot.sampleClips).toHaveLength(3);
  expect(doc.frame!.snapshot.sampleClips.filter((c) => c.enabled === false)).toHaveLength(1);

  await doc.undo(2);
  expect(doc.frame!.snapshot.tracks).toHaveLength(2);
  await doc.redo(3);
  expect(doc.frame!.snapshot.tracks).toHaveLength(4);
  await doc.save(4);
  const source = await readFile(entry, "utf8");
  expect(source).toContain(".importGenerated(");
  expect(source).not.toContain("suno_generate");

  // Reopen cleanly from saved disk files.
  const reopened = await ProjectDocument.open({ entry, projectRoot: root });
  try {
    expect(reopened.view.status, reopened.view.diagnostic?.message).toBe("ready");
    expect(reopened.frame!.snapshot.tracks).toHaveLength(4);
  } finally {
    reopened.close();
  }

  // Test immediate cancel via DocumentDispatcher.
  await dispatcher.submit({
    documentProtocolVersion: "2.0",
    sessionId: doc.sessionId,
    requestId: "stream/test/1",
    baseRevision: doc.view.revision,
    operation: {
      kind: "generator",
      command: {
        kind: "run",
        generator: "user:test.suno",
        actionId: "slow_wait",
        values: {},
        startBeat: 0,
        durationBeats: 4,
      },
    },
  });
  const slowJob = doc.view.generatorJobs!.find((j) => j.actionId === "slow_wait" && j.status === "running")!;
  await dispatcher.submit({
    documentProtocolVersion: "2.0",
    sessionId: doc.sessionId,
    requestId: "stream/test/2",
    baseRevision: doc.view.revision,
    operation: {
      kind: "generator",
      command: { kind: "cancel", jobId: slowJob.id },
    },
  });
  expect(doc.view.generatorJobs!.find((j) => j.id === slowJob.id)?.status).toBe("failed");
});
