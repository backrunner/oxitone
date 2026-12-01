import { createServer } from "node:http";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { mcpServerRegistrationSchema } from "@oxitone/protocol";
import { executeMcpAction, inspectMcpServer, sunoMcpPreset } from "../src/index.js";

const tempDirs: string[] = [];

afterEach(async () => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop()!;
    await rm(dir, { recursive: true, force: true });
  }
});

function minimalWavBytes(): Buffer {
  const data = Buffer.alloc(16);
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(48000, 24);
  header.writeUInt32LE(96000, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

it("builds a valid Suno MCP preset registration", () => {
  const preset = mcpServerRegistrationSchema.parse(sunoMcpPreset());
  expect(preset.generatorId).toBe("oxitone.suno");
  expect(preset.transport).toEqual({
    kind: "http",
    url: "https://api.suno.com/mcp",
    bearerTokenEnv: "SUNO_MCP_TOKEN",
  });
  expect(preset.actions?.map((action) => action.kind)).toEqual(["generateAudio", "transformAudio", "transformAudio"]);
});

it("inspects stdio MCP tools and executes audio, stem, pattern, and abort flows", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-mcp-stdio-"));
  tempDirs.push(dir);
  const stagingDir = join(dir, "staging");
  const mediaDir = join(dir, "media");
  await mkdir(stagingDir, { recursive: true });
  await mkdir(mediaDir, { recursive: true });
  const takeWav = join(mediaDir, "pad.wav");
  const stemDrums = join(mediaDir, "drums.wav");
  const stemBass = join(mediaDir, "bass.wav");
  await writeFile(takeWav, minimalWavBytes());
  await writeFile(stemDrums, minimalWavBytes());
  await writeFile(stemBass, minimalWavBytes());

  const serverScript = join(dir, "stdio-mcp.mjs");
  await writeFile(
    serverScript,
    `
import { createInterface } from "node:readline";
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
            name: "generate_pad",
            title: "Generate Pad",
            inputSchema: {
              type: "object",
              required: ["prompt"],
              properties: {
                prompt: { type: "string", maxLength: 512 },
                warmth: { type: "number", minimum: 0, maximum: 1, default: 0.5 },
                bpm: { type: "number" },
                durationBeats: { type: "number" },
                referenceAudioPath: { type: "string" }
              },
              additionalProperties: false
            }
          },
          {
            name: "split_audio_stems",
            title: "Split Audio Stems",
            inputSchema: {
              type: "object",
              properties: {
                sourceAudioPath: { type: "string" },
                mode: { type: "string", enum: ["2-stem", "all-stems"], default: "all-stems" }
              }
            }
          },
          {
            name: "generate_chord_pattern",
            title: "Generate Chord Pattern",
            inputSchema: {
              type: "object",
              properties: {
                root: { type: "string", default: "C" },
                bars: { type: "number" }
              }
            }
          },
          {
            name: "slow_tool",
            inputSchema: { type: "object", properties: {} }
          }
        ]
      }
    }) + "\\n");
  } else if (msg.method === "tools/call") {
    const { name, arguments: args } = msg.params;
    if (name === "generate_pad") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioTakes",
            takes: [{ label: \`Pad@\${args.bpm}\`, path: ${JSON.stringify(takeWav)}, durationBeats: args.durationBeats }]
          }
        }
      }) + "\\n");
    } else if (name === "split_audio_stems") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioStems",
            label: "Stems",
            stems: [
              { name: "Drums", path: ${JSON.stringify(stemDrums)} },
              { name: "Bass", path: ${JSON.stringify(stemBass)} }
            ]
          }
        }
      }) + "\\n");
    } else if (name === "generate_chord_pattern") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          content: [{
            type: "text",
            text: JSON.stringify({
              kind: "pattern",
              label: \`Chords-\${args.root}\`,
              lengthBeats: 4,
              notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }]
            })
          }]
        }
      }) + "\\n");
    } else if (name === "slow_tool") {
      setTimeout(() => {}, 10_000);
    }
  }
});
`,
  );

  const transport = { kind: "stdio" as const, command: process.execPath, args: [serverScript] };
  const actions = await inspectMcpServer(transport, new AbortController().signal);
  expect(actions.map((a) => [a.id, a.kind, a.acceptsReferenceAudio])).toEqual([
    ["generate_pad", "generateAudio", true],
    ["split_audio_stems", "transformAudio", false],
    ["generate_chord_pattern", "generatePattern", false],
    ["slow_tool", "generateAudio", false],
  ]);
  expect(actions[0]!.fields.map((f) => [f.id, f.kind])).toEqual([
    ["prompt", "textarea"],
    ["warmth", "number"],
  ]);

  const musicalContext = {
    bpm: 124,
    timeSignature: [4, 4] as [number, number],
    startBeat: 4,
    durationBeats: 8,
    bars: 2,
    durationSeconds: (8 * 60) / 124,
  };

  const audioResult = await executeMcpAction(
    { transport },
    {
      actionId: "generate_pad",
      actionKind: "generateAudio",
      values: { prompt: "warm pad", warmth: 0.7 },
      musicalContext,
      referenceAudioPath: takeWav,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(audioResult.kind).toBe("audioTakes");
  if (audioResult.kind === "audioTakes") {
    expect(audioResult.takes[0]!.label).toBe("Pad@124");
    expect((await readFile(audioResult.takes[0]!.path)).equals(minimalWavBytes())).toBe(true);
  }

  const stemResult = await executeMcpAction(
    { transport },
    {
      actionId: "split_audio_stems",
      actionKind: "transformAudio",
      values: { mode: "2-stem" },
      musicalContext,
      sourceAudioPath: takeWav,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(stemResult.kind).toBe("audioStems");
  if (stemResult.kind === "audioStems") {
    expect(stemResult.stems.map((s) => s.name)).toEqual(["Drums", "Bass"]);
  }

  const patternResult = await executeMcpAction(
    { transport },
    {
      actionId: "generate_chord_pattern",
      actionKind: "generatePattern",
      values: { root: "F" },
      musicalContext,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(patternResult).toEqual({
    kind: "pattern",
    label: "Chords-F",
    lengthBeats: 4,
    notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }],
  });

  const abortController = new AbortController();
  const slowPromise = executeMcpAction(
    { transport },
    { actionId: "slow_tool", actionKind: "generateAudio", values: {}, musicalContext },
    { signal: abortController.signal, stagingDir },
  );
  setTimeout(() => abortController.abort(), 50);
  await expect(slowPromise).rejects.toThrow(/cancelled|exited|aborted/);
});

it("speaks Streamable HTTP SSE with bearer token, async polling, and audio download", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-mcp-http-"));
  tempDirs.push(dir);
  let polls = 0;
  const wav = minimalWavBytes();
  let serverUrl = "";

  const server = createServer((req, res) => {
    if (req.url === "/audio/take.wav") {
      res.writeHead(200, { "content-type": "audio/wav" });
      res.end(wav);
      return;
    }
    if (req.headers.authorization !== "Bearer secret-token-123") {
      res.writeHead(401, { "content-type": "application/json" });
      res.end(JSON.stringify({ error: "unauthorized" }));
      return;
    }
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer) => chunks.push(chunk));
    req.on("end", () => {
      if (req.method === "DELETE") {
        res.writeHead(204);
        res.end();
        return;
      }
      const msg = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
        id?: number;
        method: string;
        params?: { name?: string };
      };
      if (msg.method === "notifications/initialized") {
        res.writeHead(202, { "mcp-session-id": "sess-http-1" });
        res.end();
        return;
      }
      if (msg.method === "initialize") {
        res.writeHead(200, { "content-type": "application/json", "mcp-session-id": "sess-http-1" });
        res.end(
          JSON.stringify({
            jsonrpc: "2.0",
            id: msg.id,
            result: { protocolVersion: "2025-03-26", capabilities: { tools: {} } },
          }),
        );
        return;
      }
      if (msg.method === "tools/list") {
        res.writeHead(200, { "content-type": "application/json", "mcp-session-id": "sess-http-1" });
        res.end(
          JSON.stringify({
            jsonrpc: "2.0",
            id: msg.id,
            result: {
              tools: [
                {
                  name: "generate_music",
                  inputSchema: { type: "object", properties: { prompt: { type: "string" } } },
                },
              ],
            },
          }),
        );
        return;
      }
      if (msg.method === "tools/call" && msg.params?.name === "generate_music") {
        res.writeHead(200, { "content-type": "text/event-stream", "mcp-session-id": "sess-http-1" });
        res.end(
          `event: message\ndata: ${JSON.stringify({
            jsonrpc: "2.0",
            id: msg.id,
            result: { structuredContent: { status: "queued", taskId: "suno-job-9" } },
          })}\n\n`,
        );
        return;
      }
      if (msg.method === "tools/call" && msg.params?.name === "get_task_status") {
        polls++;
        res.writeHead(200, { "content-type": "application/json", "mcp-session-id": "sess-http-1" });
        const body =
          polls < 2
            ? { status: "streaming", taskId: "suno-job-9" }
            : {
                status: "complete",
                taskId: "suno-job-9",
                takes: [{ label: "Suno Take A", url: `${serverUrl}/audio/take.wav` }],
              };
        res.end(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { structuredContent: body } }));
      }
    });
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("unexpected address");
  serverUrl = `http://127.0.0.1:${address.port}`;

  const previous = process.env.TEST_SUNO_MCP_TOKEN;
  delete process.env.TEST_SUNO_MCP_TOKEN;
  try {
    const preset = sunoMcpPreset({ url: `${serverUrl}/mcp`, bearerTokenEnv: "TEST_SUNO_MCP_TOKEN" });
    await expect(inspectMcpServer(preset.transport, new AbortController().signal)).rejects.toThrow(
      /TEST_SUNO_MCP_TOKEN/,
    );

    process.env.TEST_SUNO_MCP_TOKEN = "secret-token-123";
    const progress: string[] = [];
    const output = await executeMcpAction(
      {
        transport: preset.transport,
        polling: { ...preset.polling!, intervalMs: 50, maxAttempts: 10 },
      },
      {
        actionId: "generate_music",
        actionKind: "generateAudio",
        values: { prompt: "ambient house" },
        musicalContext: {
          bpm: 120,
          timeSignature: [4, 4],
          startBeat: 0,
          durationBeats: 8,
          bars: 2,
          durationSeconds: 4,
        },
      },
      {
        signal: new AbortController().signal,
        stagingDir: dir,
        reportProgress: (msg) => progress.push(msg),
      },
    );
    expect(polls).toBe(2);
    expect(progress.length).toBeGreaterThanOrEqual(2);
    expect(output.kind).toBe("audioTakes");
    if (output.kind === "audioTakes") {
      expect(output.takes[0]!.label).toBe("Suno Take A");
      expect((await readFile(output.takes[0]!.path)).equals(wav)).toBe(true);
    }
  } finally {
    if (previous === undefined) delete process.env.TEST_SUNO_MCP_TOKEN;
    else process.env.TEST_SUNO_MCP_TOKEN = previous;
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

it("retains initial taskId across intermediate polls and fails closed on failed status, symlinks, and oversized downloads", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-mcp-edge-"));
  tempDirs.push(dir);
  const wav = minimalWavBytes();
  const realWav = join(dir, "real.wav");
  const linkWav = join(dir, "link.wav");
  await writeFile(realWav, wav);
  await symlink(realWav, linkWav);

  let mode: "omit-id-complete" | "omit-id-failed" | "oversized" | "symlink" = "omit-id-complete";
  let processingCount = 0;
  let serverUrl = "";
  const server = createServer((req, res) => {
    if (req.url === "/audio/huge.wav") {
      res.writeHead(200, { "content-type": "audio/wav", "content-length": String(300 * 1024 * 1024) });
      res.end();
      return;
    }
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer) => chunks.push(chunk));
    req.on("end", () => {
      if (req.method === "DELETE") {
        res.writeHead(204);
        res.end();
        return;
      }
      const msg = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
        id?: number;
        method: string;
        params?: { name?: string };
      };
      if (msg.method === "notifications/initialized") {
        res.writeHead(202);
        res.end();
        return;
      }
      if (msg.method === "initialize") {
        res.writeHead(200, { "content-type": "application/json" });
        res.end(
          JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: "2025-03-26", capabilities: {} } }),
        );
        return;
      }
      if (msg.method === "tools/list") {
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { tools: [] } }));
        return;
      }
      if (msg.method === "tools/call" && msg.params?.name === "generate_music") {
        let body: unknown;
        if (mode === "oversized") body = { audioUrl: `${serverUrl}/audio/huge.wav` };
        else if (mode === "symlink") body = { path: linkWav };
        else body = { status: "queued", taskId: "job-77" };
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { structuredContent: body } }));
        return;
      }
      if (msg.method === "tools/call" && msg.params?.name === "get_task_status") {
        res.writeHead(200, { "content-type": "application/json" });
        if (mode === "omit-id-failed") {
          res.end(
            JSON.stringify({
              jsonrpc: "2.0",
              id: msg.id,
              result: { structuredContent: { status: "failed", error: "quota exceeded" } },
            }),
          );
          return;
        }
        processingCount++;
        const body =
          processingCount === 1
            ? { status: "processing" }
            : { status: "complete", takes: [{ label: "Ok", path: realWav }] };
        res.end(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { structuredContent: body } }));
      }
    });
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("unexpected address");
  serverUrl = `http://127.0.0.1:${address.port}`;
  const ctx = {
    bpm: 120,
    timeSignature: [4, 4] as [number, number],
    startBeat: 0,
    durationBeats: 4,
    bars: 1,
    durationSeconds: 2,
  };
  const cfg = {
    transport: { kind: "http" as const, url: `${serverUrl}/mcp` },
    polling: { statusTool: "get_task_status", intervalMs: 10, maxAttempts: 5 },
  };
  try {
    const ok = await executeMcpAction(
      cfg,
      { actionId: "generate_music", actionKind: "generateAudio", values: {}, musicalContext: ctx },
      { signal: new AbortController().signal, stagingDir: dir },
    );
    expect(ok.kind).toBe("audioTakes");
    expect(processingCount).toBe(2);

    mode = "omit-id-failed";
    await expect(
      executeMcpAction(
        cfg,
        { actionId: "generate_music", actionKind: "generateAudio", values: {}, musicalContext: ctx },
        { signal: new AbortController().signal, stagingDir: dir },
      ),
    ).rejects.toThrow(/quota exceeded/);

    mode = "symlink";
    await expect(
      executeMcpAction(
        cfg,
        { actionId: "generate_music", actionKind: "generateAudio", values: {}, musicalContext: ctx },
        { signal: new AbortController().signal, stagingDir: dir },
      ),
    ).rejects.toThrow(/256 MiB|regular file/);

    mode = "oversized";
    await expect(
      executeMcpAction(
        cfg,
        { actionId: "generate_music", actionKind: "generateAudio", values: {}, musicalContext: ctx },
        { signal: new AbortController().signal, stagingDir: dir },
      ),
    ).rejects.toThrow(/256 MiB/);
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});
