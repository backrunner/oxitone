import { createInterface } from "node:readline";
import { callDaemonJson, ensureDaemonRunning } from "./daemon-client.mjs";
import { MCP_TOOLS, PLUGIN_ID, PLUGIN_VERSION } from "./manifest.mjs";

const PROTOCOL_VERSION = "2025-03-26";

function writeJsonRpc(stream, message) {
  stream.write(`${JSON.stringify(message)}\n`);
}

function makeToolResult(payload, isError = false) {
  return {
    content: [{ type: "text", text: JSON.stringify(payload) }],
    structuredContent: payload,
    ...(isError ? { isError: true } : {}),
  };
}

export async function runMcpStdioProxy(options = {}) {
  const input = options.input ?? process.stdin;
  const output = options.output ?? process.stdout;
  const activeTasks = new Set();
  let daemonBaseUrl = null;
  let shuttingDown = false;

  const getBaseUrl = async () => {
    if (daemonBaseUrl) return daemonBaseUrl;
    const ensured = await ensureDaemonRunning({
      daemonUrl: options.daemonUrl,
      autoStart: options.autoStart !== false,
    });
    daemonBaseUrl = ensured.baseUrl;
    return daemonBaseUrl;
  };

  const cancelOwnedTasks = async () => {
    if (shuttingDown || !daemonBaseUrl || activeTasks.size === 0) return;
    shuttingDown = true;
    const ids = [...activeTasks];
    activeTasks.clear();
    await Promise.allSettled(ids.map((taskId) => callDaemonJson(daemonBaseUrl, "/tasks/cancel", { taskId }, 1500)));
  };

  const onSignal = () => {
    void cancelOwnedTasks().finally(() => {
      if (!options.keepProcessAliveOnSignal) process.exit(0);
    });
  };
  process.once("SIGTERM", onSignal);
  process.once("SIGINT", onSignal);

  const handleCallTool = async (params) => {
    const toolName = String(params?.name ?? "");
    const args = typeof params?.arguments === "object" && params?.arguments !== null ? params.arguments : {};
    const baseUrl = await getBaseUrl();

    if (toolName === "get_task_status") {
      const taskId = String(args.taskId ?? "");
      if (!taskId) return makeToolResult({ status: "failed", error: "taskId is required" }, true);
      const statusPayload = await callDaemonJson(baseUrl, "/tasks/status", { taskId });
      const st = String(statusPayload.status ?? "").toLowerCase();
      if (["completed", "complete", "done", "succeeded", "failed", "error", "cancelled"].includes(st)) {
        activeTasks.delete(taskId);
      }
      return makeToolResult(statusPayload);
    }

    if (toolName === "cancel_task") {
      const taskId = String(args.taskId ?? "");
      activeTasks.delete(taskId);
      const res = await callDaemonJson(baseUrl, "/tasks/cancel", { taskId });
      return makeToolResult(res);
    }

    const started = await callDaemonJson(baseUrl, "/tasks/submit", {
      actionId: toolName,
      arguments: args,
    });
    if (typeof started.taskId === "string" && started.taskId && started.status !== "completed") {
      activeTasks.add(started.taskId);
    }
    return makeToolResult(started);
  };

  const rl = createInterface({ input, crlfDelay: Infinity });
  for await (const rawLine of rl) {
    const line = rawLine.trim();
    if (!line) continue;
    let msg;
    try {
      msg = JSON.parse(line);
    } catch {
      continue;
    }
    if (msg.id === undefined || msg.id === null) {
      if (msg.method === "notifications/cancelled") {
        await cancelOwnedTasks();
      }
      continue;
    }

    try {
      if (msg.method === "initialize") {
        writeJsonRpc(output, {
          jsonrpc: "2.0",
          id: msg.id,
          result: {
            protocolVersion: PROTOCOL_VERSION,
            capabilities: { tools: {} },
            serverInfo: { name: PLUGIN_ID, version: PLUGIN_VERSION },
          },
        });
      } else if (msg.method === "tools/list") {
        writeJsonRpc(output, {
          jsonrpc: "2.0",
          id: msg.id,
          result: { tools: MCP_TOOLS },
        });
      } else if (msg.method === "tools/call") {
        const result = await handleCallTool(msg.params);
        writeJsonRpc(output, { jsonrpc: "2.0", id: msg.id, result });
      } else if (msg.method === "ping") {
        writeJsonRpc(output, { jsonrpc: "2.0", id: msg.id, result: {} });
      } else {
        writeJsonRpc(output, {
          jsonrpc: "2.0",
          id: msg.id,
          error: { code: -32601, message: `Method not found: ${String(msg.method)}` },
        });
      }
    } catch (error) {
      writeJsonRpc(output, {
        jsonrpc: "2.0",
        id: msg.id,
        error: {
          code: -32000,
          message: error instanceof Error ? error.message : String(error),
        },
      });
    }
  }

  process.removeListener("SIGTERM", onSignal);
  process.removeListener("SIGINT", onSignal);
}
