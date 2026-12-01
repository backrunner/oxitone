import { ErrorCode, OxitoneError, type McpTransportSpec } from "@oxitone/protocol";
import type { McpCallResult, McpClientTransport, McpToolDefinition } from "./types.js";

const PROTOCOL_VERSION = "2025-03-26";

interface JsonRpcMessage {
  id?: unknown;
  result?: unknown;
  error?: { code?: unknown; message?: unknown };
}

function parseSseResponse(body: string, requestId: number): JsonRpcMessage | undefined {
  const blocks = body.split(/\r?\n\r?\n/);
  for (const block of blocks) {
    const dataLines = block
      .split(/\r?\n/)
      .filter((line) => line.startsWith("data:"))
      .map((line) => line.slice(5).trimStart());
    if (dataLines.length === 0) continue;
    const raw = dataLines.join("\n").trim();
    if (!raw || raw === "[DONE]") continue;
    try {
      const parsed = JSON.parse(raw) as JsonRpcMessage | JsonRpcMessage[];
      const messages = Array.isArray(parsed) ? parsed : [parsed];
      const match = messages.find((item) => item.id === requestId);
      if (match) return match;
    } catch {
      /* Ignore malformed SSE event chunks that are not the target JSON-RPC response. */
    }
  }
  return undefined;
}

/** Connect to a Streamable HTTP MCP server using JSON or SSE responses. */
export async function openHttpMcpTransport(
  spec: Extract<McpTransportSpec, { kind: "http" }>,
  signal: AbortSignal,
): Promise<McpClientTransport> {
  const parsedUrl = new URL(spec.url);
  if (parsedUrl.protocol !== "http:" && parsedUrl.protocol !== "https:") {
    throw new OxitoneError(ErrorCode.PluginManifestMismatch, "HTTP MCP transport requires http:// or https:// URL");
  }
  let nextId = 1;
  let sessionId: string | undefined;

  const baseHeaders = (): Record<string, string> => {
    const headers: Record<string, string> = {
      ...(spec.headers ?? {}),
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "mcp-protocol-version": PROTOCOL_VERSION,
    };
    if (spec.bearerTokenEnv) {
      const token = process.env[spec.bearerTokenEnv]?.trim();
      if (token) headers.authorization = `Bearer ${token}`;
    }
    if (sessionId) headers["mcp-session-id"] = sessionId;
    return headers;
  };

  const send = async (payload: Record<string, unknown>, requestId?: number): Promise<unknown> => {
    let response: Response;
    try {
      response = await fetch(parsedUrl, {
        method: "POST",
        headers: baseHeaders(),
        body: JSON.stringify(payload),
        signal,
      });
    } catch (error) {
      throw new OxitoneError(
        signal.aborted ? ErrorCode.PluginHostTimeout : ErrorCode.PluginHostUnavailable,
        error instanceof Error ? error.message : String(error),
      );
    }
    const nextSession = response.headers.get("mcp-session-id");
    if (nextSession) sessionId = nextSession;
    if (response.status === 401 || response.status === 403) {
      const hint = spec.bearerTokenEnv
        ? `Set ${spec.bearerTokenEnv} or complete OAuth authorization for ${parsedUrl.origin}`
        : `Authentication required for ${parsedUrl.origin}`;
      throw new OxitoneError(
        ErrorCode.PluginHostUnavailable,
        `MCP server rejected credentials (${response.status}): ${hint}`,
      );
    }
    if (!response.ok) {
      const text = await response.text().catch(() => "");
      throw new OxitoneError(
        ErrorCode.PluginHostUnavailable,
        `MCP HTTP error ${response.status}${text ? `: ${text.slice(0, 256)}` : ""}`,
      );
    }
    if (requestId === undefined) return undefined;
    if (response.status === 204) {
      throw new OxitoneError(ErrorCode.PluginHostCrashed, "MCP HTTP server returned 204 for JSON-RPC request");
    }
    const contentType = response.headers.get("content-type") ?? "";
    const text = await response.text();
    const message = contentType.includes("text/event-stream")
      ? parseSseResponse(text, requestId)
      : (JSON.parse(text) as JsonRpcMessage);
    if (!message) {
      throw new OxitoneError(ErrorCode.PluginHostCrashed, "MCP HTTP response omitted matching JSON-RPC id");
    }
    if (message.error) {
      throw new OxitoneError(
        ErrorCode.PluginHostCrashed,
        typeof message.error.message === "string" ? message.error.message : "MCP JSON-RPC error",
      );
    }
    return message.result;
  };

  const request = <T>(method: string, params?: Record<string, unknown>): Promise<T> => {
    const id = nextId++;
    return send({ jsonrpc: "2.0", id, method, ...(params ? { params } : {}) }, id) as Promise<T>;
  };

  await request("initialize", {
    protocolVersion: PROTOCOL_VERSION,
    capabilities: {},
    clientInfo: { name: "oxitone-mcp", version: "0.1.0" },
  });
  await send({ jsonrpc: "2.0", method: "notifications/initialized" });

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
    async close() {
      if (!sessionId) return;
      await fetch(parsedUrl, { method: "DELETE", headers: baseHeaders() }).catch(() => {});
    },
  };
}
