import { access } from "node:fs/promises";
import { join } from "node:path";
import { ErrorCode } from "@oxitone/protocol";
import { afterEach, expect, it, vi } from "vitest";
import { executeMcpAction, type GeneratorRunInput, type McpClientTransport } from "../src/index.js";
import * as stdio from "../src/transport-stdio.js";
import { createTempDirRegistry } from "./helpers.js";

const temps = createTempDirRegistry();
afterEach(async () => temps.cleanup());

// Withhold exactly one response. The marker keeps cancellation independent
// of the time needed to launch the server and finish the earlier requests.
const server = `
import { writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
const lines = createInterface({ input: process.stdin });
lines.on("line", (line) => {
  const { id, method } = JSON.parse(line);
  if (id === undefined) return;
  if (method === process.argv[1]) {
    writeFileSync(process.argv[2], method);
    return;
  }
  const result = method === "tools/list" ? { tools: [] } : { capabilities: {} };
  console.log(JSON.stringify({ jsonrpc: "2.0", id, result }));
});
`;

const transport = {
  kind: "stdio" as const,
  command: process.execPath,
  args: ["--input-type=module", "-e", server],
};

const action: GeneratorRunInput = {
  actionId: "generate",
  actionKind: "generateAudio",
  values: {},
  musicalContext: { bpm: 120, timeSignature: [4, 4], startBeat: 0, durationBeats: 4, bars: 1, durationSeconds: 2 },
};

it.each(["initialize", "tools/list", "tools/call"])("preserves cancellation during %s", async (phase) => {
  const stagingDir = await temps.make("oxitone-mcp-cancel-");
  const ready = join(stagingDir, "ready");
  const controller = new AbortController();
  const pending = executeMcpAction({ transport: { ...transport, args: [...transport.args, phase, ready] } }, action, {
    signal: controller.signal,
    stagingDir,
  });

  try {
    await Promise.race([pending, vi.waitFor(() => access(ready), { timeout: 3_000 })]);
  } finally {
    controller.abort();
  }
  await expect(pending).rejects.toMatchObject({
    code: ErrorCode.PluginHostTimeout,
    message: expect.stringMatching(/cancelled|aborted/),
  });
});

it("distinguishes cancellation between requests from a normal close", async () => {
  const controller = new AbortController();
  const cancelled = await stdio.openStdioMcpTransport(transport, controller.signal);
  controller.abort();
  await expect(cancelled.listTools()).rejects.toMatchObject({ code: ErrorCode.PluginHostTimeout });
  await cancelled.close();

  const closed = await stdio.openStdioMcpTransport(transport, new AbortController().signal);
  await closed.close();
  await expect(closed.listTools()).rejects.toMatchObject({ code: ErrorCode.PluginHostUnavailable });
});

it.each(["cancel on success", "cancel on error", "unsupported"])(
  "checks dispatch after discovery: %s",
  async (mode) => {
    const controller = new AbortController();
    const callTool = vi.fn<McpClientTransport["callTool"]>().mockRejectedValue(new Error("tool reached"));
    const close = vi.fn<McpClientTransport["close"]>().mockResolvedValue(undefined);
    const open = vi.spyOn(stdio, "openStdioMcpTransport").mockResolvedValue({
      async listTools() {
        if (mode !== "unsupported") controller.abort();
        if (mode === "cancel on success") return [];
        throw new Error("no tool list");
      },
      callTool,
      close,
    });
    try {
      const pending = executeMcpAction({ transport }, action, { signal: controller.signal, stagingDir: "" });
      if (mode === "unsupported") {
        await expect(pending).rejects.toThrow("tool reached");
        expect(callTool).toHaveBeenCalledOnce();
      } else {
        await expect(pending).rejects.toMatchObject({ code: ErrorCode.PluginHostTimeout });
        expect(callTool).not.toHaveBeenCalled();
      }
      expect(close).toHaveBeenCalledOnce();
    } finally {
      open.mockRestore();
    }
  },
);
