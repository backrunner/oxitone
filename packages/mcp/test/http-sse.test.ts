import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { afterEach, expect, it } from "vitest";
import { executeMcpAction, inspectMcpServer, sunoMcpPreset } from "../src/index.js";
import { createTempDirRegistry, minimalWavBytes } from "./helpers.js";

const temps = createTempDirRegistry();
afterEach(async () => temps.cleanup());

it("speaks Streamable HTTP SSE with bearer token, async polling, and audio download", async () => {
  const dir = await temps.make("oxitone-mcp-http-");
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
