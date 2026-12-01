import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { ProjectDocument } from "../src/source/index.js";
import { DocumentDispatcher } from "../src/source/document/document-dispatch.js";

const cleanup: (() => Promise<unknown>)[] = [];

afterEach(async () => {
  while (cleanup.length > 0) {
    await cleanup.pop()!();
  }
});

function wavBytes(seconds = 0.1): Buffer {
  const frames = Math.round(48_000 * seconds);
  const data = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++) {
    data.writeInt16LE(Math.round(Math.sin(i / 24) * 8000), i * 2);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(48_000, 24);
  header.writeUInt32LE(96_000, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

async function waitFor<T>(fn: () => T | undefined, timeoutMs = 10_000): Promise<T> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const value = fn();
    if (value !== undefined) return value;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error("Timed out waiting for generator job completion");
}

async function createDawFixture() {
  const root = await mkdtemp(join(tmpdir(), "oxitone-gen-daw-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(fileURLToPath(new URL("../../core", import.meta.url)), join(root, "node_modules/@oxitone/core"), "dir");
  await symlink(
    fileURLToPath(new URL("../../protocol", import.meta.url)),
    join(root, "node_modules/@oxitone/protocol"),
    "dir",
  );
  const previousConfig = process.env.OXITONE_MCP_CONFIG;
  const userConfig = join(root, "user-mcp.json");
  process.env.OXITONE_MCP_CONFIG = userConfig;
  cleanup.push(async () => {
    if (previousConfig === undefined) delete process.env.OXITONE_MCP_CONFIG;
    else process.env.OXITONE_MCP_CONFIG = previousConfig;
  });

  const mediaDir = join(root, "mcp-media");
  await mkdir(mediaDir, { recursive: true });
  const padWav = join(mediaDir, "pad.wav");
  const drumsWav = join(mediaDir, "drums.wav");
  const bassWav = join(mediaDir, "bass.wav");
  await writeFile(padWav, wavBytes(2.0));
  await writeFile(drumsWav, wavBytes(2.0));
  await writeFile(bassWav, wavBytes(2.0));

  const mcpServer = join(root, "mcp-server.mjs");
  await writeFile(
    mcpServer,
    `
import { createInterface } from "node:readline";
import { statSync } from "node:fs";
const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: "2025-03-26", capabilities: { tools: {} } } }) + "\\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0",
      id: msg.id,
      result: {
        tools: [
          {
            name: "suno_generate",
            title: "Generate Audio",
            inputSchema: {
              type: "object",
              required: ["prompt"],
              properties: {
                prompt: { type: "string", maxLength: 500 },
                bpm: { type: "number" },
                durationBeats: { type: "number" },
                referenceAudioPath: { type: "string" }
              }
            }
          },
          {
            name: "split_stems",
            title: "Split Stems",
            inputSchema: {
              type: "object",
              properties: {
                sourceAudioPath: { type: "string" },
                mode: { type: "string", enum: ["2-stem", "all-stems"] }
              }
            }
          },
          {
            name: "slow_wait",
            title: "Slow Task",
            inputSchema: { type: "object", properties: {} }
          }
        ]
      }
    }) + "\\n");
  } else if (msg.method === "tools/call") {
    const { name, arguments: args } = msg.params;
    if (name === "suno_generate") {
      if (!args.referenceAudioPath || statSync(args.referenceAudioPath).size <= 44) {
        process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { isError: true, content: [{ type: "text", text: "missing ref bounce" }] } }) + "\\n");
        return;
      }
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioTakes",
            takes: [{ label: \`Pad-\${args.bpm}\`, path: ${JSON.stringify(padWav)}, durationBeats: args.durationBeats }]
          }
        }
      }) + "\\n");
    } else if (name === "split_stems") {
      if (!args.sourceAudioPath || statSync(args.sourceAudioPath).size <= 44) {
        process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { isError: true, content: [{ type: "text", text: "missing source clip" }] } }) + "\\n");
        return;
      }
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioStems",
            label: "Split Stems",
            stems: [
              { name: "Drums", path: ${JSON.stringify(drumsWav)} },
              { name: "Bass", path: ${JSON.stringify(bassWav)} }
            ]
          }
        }
      }) + "\\n");
    } else if (name === "slow_wait") {
      setTimeout(() => {}, 10_000);
    }
  }
});
`,
  );

  await writeFile(join(root, "package.json"), JSON.stringify({ name: "song" }));

  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    "import { Project, chord } from '@oxitone/core'; const p = new Project(); p.setTempo(125); const ch = p.addChannel(); p.addTrack('Lead').use(ch).pattern(chord(60, 'major')).at({ bar: 1 }); export default p;\n",
  );
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return { root, entry, doc, mcpServer };
}

it("runs MCP audio generation with reference bounce, stem splitting, and cancellation", async () => {
  const { root, entry, doc, mcpServer } = await createDawFixture();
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
