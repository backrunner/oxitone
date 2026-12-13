import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import test from "node:test";
import { installDawGenerator, uninstallDawGenerator } from "../src/installer.mjs";
import { PLUGIN_ID } from "../src/manifest.mjs";
import { runMcpStdioProxy } from "../src/mcp-stdio-proxy.mjs";

test("installs and uninstalls user-scope DAW generator manifest atomically", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxi-ace-cfg-"));
  const configPath = join(dir, "mcp-generators.json");
  try {
    const installed = await installDawGenerator({ configPath });
    assert.equal(installed.generatorId, PLUGIN_ID);
    const parsed = JSON.parse(await readFile(configPath, "utf8"));
    assert.equal(parsed.formatVersion, 1);
    assert.equal(parsed.generators.length, 1);
    assert.equal(parsed.generators[0].generatorId, PLUGIN_ID);
    assert.equal(parsed.generators[0].transport.kind, "stdio");
    assert.equal(parsed.generators[0].actions.length, 3);

    const removed = await uninstallDawGenerator({ configPath });
    assert.equal(removed.removed, true);
    const after = JSON.parse(await readFile(configPath, "utf8"));
    assert.equal(after.generators.length, 0);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("MCP stdio proxy forwards tools/list, async polling, and notification cancellation", async () => {
  const cancelledIds = [];
  let pollCount = 0;

  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (chunk) => {
      body += chunk.toString("utf8");
    });
    req.on("end", () => {
      res.setHeader("content-type", "application/json");
      if (req.url === "/health") {
        res.end(JSON.stringify({ ok: true }));
        return;
      }
      if (req.url === "/tasks/submit") {
        const parsed = JSON.parse(body);
        res.end(
          JSON.stringify({
            taskId: parsed.actionId === "split_stems" ? "task_stems_1" : "task_cancel_1",
            status: "queued",
          }),
        );
        return;
      }
      if (req.url === "/tasks/status") {
        pollCount += 1;
        if (pollCount === 1) {
          res.end(JSON.stringify({ taskId: "task_stems_1", status: "Splitting 12 Stems (RoFormer) 55%" }));
        } else {
          res.end(
            JSON.stringify({
              taskId: "task_stems_1",
              status: "completed",
              kind: "audioStems",
              label: "Suno 12 Stems",
              stems: [
                { name: "Lead Vocals", path: "/tmp/01-lead-vocals.wav" },
                { name: "Drums", path: "/tmp/03-drums.wav" },
              ],
            }),
          );
        }
        return;
      }
      if (req.url === "/tasks/cancel") {
        const parsed = JSON.parse(body);
        cancelledIds.push(parsed.taskId);
        res.end(JSON.stringify({ ok: true, cancelled: parsed.taskId }));
        return;
      }
      res.statusCode = 404;
      res.end(JSON.stringify({ error: "not found" }));
    });
  });

  await new Promise((resolveListen) => server.listen(0, "127.0.0.1", resolveListen));
  const address = server.address();
  const daemonUrl = `http://127.0.0.1:${address.port}`;

  const input = new PassThrough();
  const output = new PassThrough();
  const responses = [];
  let buffer = "";
  output.on("data", (chunk) => {
    buffer += chunk.toString("utf8");
    const lines = buffer.split("\n");
    buffer = lines.pop() ?? "";
    for (const line of lines) {
      if (line.trim()) responses.push(JSON.parse(line));
    }
  });

  const proxyPromise = runMcpStdioProxy({
    input,
    output,
    daemonUrl,
    autoStart: false,
    keepProcessAliveOnSignal: true,
  });

  const send = (obj) => input.write(`${JSON.stringify(obj)}\n`);
  const waitForCount = async (expected) => {
    const deadline = Date.now() + 3000;
    while (responses.length < expected && Date.now() < deadline) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.equal(responses.length >= expected, true);
  };

  try {
    send({ jsonrpc: "2.0", id: 1, method: "initialize", params: {} });
    send({ jsonrpc: "2.0", id: 2, method: "tools/list" });
    await waitForCount(2);
    assert.equal(responses[1].result.tools.length, 3);

    send({
      jsonrpc: "2.0",
      id: 3,
      method: "tools/call",
      params: { name: "split_stems", arguments: { mode: "12-stem", sourceAudioPath: "/tmp/mix.wav" } },
    });
    await waitForCount(3);
    assert.equal(responses[2].result.structuredContent.taskId, "task_stems_1");

    send({
      jsonrpc: "2.0",
      id: 4,
      method: "tools/call",
      params: { name: "get_task_status", arguments: { taskId: "task_stems_1" } },
    });
    send({
      jsonrpc: "2.0",
      id: 5,
      method: "tools/call",
      params: { name: "get_task_status", arguments: { taskId: "task_stems_1" } },
    });
    await waitForCount(5);
    assert.match(responses[3].result.structuredContent.status, /Splitting 12 Stems/);
    assert.equal(responses[4].result.structuredContent.status, "completed");
    assert.equal(responses[4].result.structuredContent.stems.length, 2);

    // Submit a second task and trigger cancellation notification
    send({
      jsonrpc: "2.0",
      id: 6,
      method: "tools/call",
      params: { name: "generate_music", arguments: { prompt: " Ambient synthwave " } },
    });
    await waitForCount(6);
    send({ jsonrpc: "2.0", method: "notifications/cancelled" });
    await new Promise((r) => setTimeout(r, 60));
    assert.deepEqual(cancelledIds, ["task_cancel_1"]);
  } finally {
    input.end();
    await proxyPromise;
    await new Promise((resolveClose) => server.close(resolveClose));
  }
});
