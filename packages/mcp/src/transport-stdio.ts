import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { ErrorCode, OxitoneError, type McpTransportSpec } from "@oxitone/protocol";
import type { McpCallResult, McpClientTransport, McpToolDefinition } from "./types.js";

interface PendingRequest {
  resolve(value: unknown): void;
  reject(reason: unknown): void;
}

const PROTOCOL_VERSION = "2025-03-26";

/** Spawn a local stdio MCP server speaking newline-delimited JSON-RPC 2.0. */
export async function openStdioMcpTransport(
  spec: Extract<McpTransportSpec, { kind: "stdio" }>,
  signal: AbortSignal,
): Promise<McpClientTransport> {
  if (signal.aborted) {
    throw new OxitoneError(ErrorCode.PluginHostTimeout, "MCP request aborted before launch");
  }
  const child = spawn(spec.command, [...(spec.args ?? [])], {
    stdio: ["pipe", "pipe", "pipe"],
    windowsHide: true,
  });
  let nextId = 1;
  let closed = false;
  let stderr = "";
  const pending = new Map<number, PendingRequest>();

  const rejectAll = (error: OxitoneError) => {
    for (const [id, entry] of pending) {
      pending.delete(id);
      entry.reject(error);
    }
  };

  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk: string) => {
    if (stderr.length < 4096) stderr += chunk.slice(0, 4096 - stderr.length);
  });

  const rl = createInterface({ input: child.stdout, crlfDelay: Infinity });
  rl.on("line", (line) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    let message: { id?: unknown; result?: unknown; error?: { code?: unknown; message?: unknown } };
    try {
      message = JSON.parse(trimmed) as typeof message;
    } catch {
      return;
    }
    if (typeof message.id !== "number") return;
    const entry = pending.get(message.id);
    if (!entry) return;
    pending.delete(message.id);
    if (message.error) {
      entry.reject(
        new OxitoneError(
          ErrorCode.PluginHostCrashed,
          typeof message.error.message === "string" ? message.error.message : "MCP JSON-RPC error",
        ),
      );
      return;
    }
    entry.resolve(message.result);
  });

  child.on("error", (error) => {
    closed = true;
    rejectAll(new OxitoneError(ErrorCode.PluginHostUnavailable, `MCP stdio launch failed: ${error.message}`));
  });
  child.on("close", (code) => {
    closed = true;
    const suffix = stderr.trim() ? `: ${stderr.trim()}` : "";
    rejectAll(new OxitoneError(ErrorCode.PluginHostCrashed, `MCP stdio server exited (${code ?? "signal"})${suffix}`));
  });

  const close = async () => {
    closed = true;
    signal.removeEventListener("abort", onAbort);
    rl.close();
    if (!child.killed && child.exitCode === null) {
      child.kill("SIGTERM");
      await new Promise<void>((resolve) => {
        const timer = setTimeout(() => {
          if (child.exitCode === null) child.kill("SIGKILL");
          resolve();
        }, 250);
        child.once("close", () => {
          clearTimeout(timer);
          resolve();
        });
      });
    }
  };

  const onAbort = () => {
    rejectAll(new OxitoneError(ErrorCode.PluginHostTimeout, "MCP request cancelled"));
    void close();
  };
  signal.addEventListener("abort", onAbort, { once: true });

  const request = <T>(method: string, params?: Record<string, unknown>): Promise<T> => {
    if (signal.aborted) {
      return Promise.reject(new OxitoneError(ErrorCode.PluginHostTimeout, "MCP request cancelled"));
    }
    if (closed) {
      return Promise.reject(new OxitoneError(ErrorCode.PluginHostUnavailable, "MCP stdio transport is closed"));
    }
    const id = nextId++;
    return new Promise<T>((resolve, reject) => {
      pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
      const payload = JSON.stringify({ jsonrpc: "2.0", id, method, ...(params ? { params } : {}) });
      child.stdin.write(`${payload}\n`, (error) => {
        if (error) {
          pending.delete(id);
          reject(new OxitoneError(ErrorCode.PluginHostCrashed, `Failed to write MCP stdio request: ${error.message}`));
        }
      });
    });
  };

  const notify = (method: string, params?: Record<string, unknown>) => {
    if (closed || signal.aborted) return;
    child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method, ...(params ? { params } : {}) })}\n`);
  };

  try {
    await request("initialize", {
      protocolVersion: PROTOCOL_VERSION,
      capabilities: {},
      clientInfo: { name: "oxitone-mcp", version: "0.1.0" },
    });
    notify("notifications/initialized");
  } catch (error) {
    await close();
    throw error;
  }

  return {
    async listTools() {
      const tools: McpToolDefinition[] = [];
      let cursor: string | undefined;
      for (let page = 0; page < 16; page++) {
        const result = await request<{ tools?: McpToolDefinition[]; nextCursor?: string }>(
          "tools/list",
          cursor ? { cursor } : undefined,
        );
        if (Array.isArray(result.tools)) tools.push(...result.tools);
        if (!result.nextCursor) break;
        cursor = result.nextCursor;
      }
      return tools;
    },
    callTool(name, args) {
      return request<McpCallResult>("tools/call", { name, arguments: args });
    },
    close,
  };
}
