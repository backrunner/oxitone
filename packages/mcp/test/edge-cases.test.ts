import { createServer } from "node:http";
import { symlink, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { executeMcpAction } from "../src/index.js";
import { createTempDirRegistry, minimalWavBytes } from "./helpers.js";

const temps = createTempDirRegistry();
afterEach(async () => temps.cleanup());

it("retains initial taskId across intermediate polls and fails closed on failed status, symlinks, and oversized downloads", async () => {
  const dir = await temps.make("oxitone-mcp-edge-");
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
