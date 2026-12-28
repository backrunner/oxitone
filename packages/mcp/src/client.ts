import {
  ErrorCode,
  OxitoneError,
  type GeneratorAction,
  type McpPollingSpec,
  type McpTransportSpec,
} from "@oxitone/protocol";
import { normalizeMcpOutput, resolveMcpResultWithPolling } from "./result-normalizer.js";
import { buildMcpToolArguments, toolsToGeneratorActions } from "./schema-bridge.js";
import { openHttpMcpTransport } from "./transport-http.js";
import { openStdioMcpTransport } from "./transport-stdio.js";
import type { GeneratorRunContext, GeneratorRunInput, GeneratorRunOutput, McpClientTransport } from "./types.js";

async function connect(spec: McpTransportSpec, signal: AbortSignal): Promise<McpClientTransport> {
  return spec.kind === "stdio" ? openStdioMcpTransport(spec, signal) : openHttpMcpTransport(spec, signal);
}

/** Connect to an MCP server and project its tools/list schemas into DAW actions. */
export async function inspectMcpServer(transport: McpTransportSpec, signal: AbortSignal): Promise<GeneratorAction[]> {
  const client = await connect(transport, signal);
  try {
    const tools = await client.listTools();
    return toolsToGeneratorActions(tools);
  } finally {
    await client.close();
  }
}

/** Invoke a single MCP tool action with DAW musical context and optional async polling. */
export async function executeMcpAction(
  config: { transport: McpTransportSpec; polling?: McpPollingSpec },
  input: GeneratorRunInput,
  context: GeneratorRunContext,
): Promise<GeneratorRunOutput> {
  const client = await connect(config.transport, context.signal);
  try {
    // Discovery is optional for registered tools. A cancelled lookup must
    // stop here even if the server sent a schema before the abort arrived.
    const tools = await client.listTools().catch(() => []);
    if (context.signal.aborted) {
      throw new OxitoneError(ErrorCode.PluginHostTimeout, "MCP request cancelled");
    }
    const tool = tools.find((entry) => entry.name === input.actionId);
    const args = buildMcpToolArguments(tool?.inputSchema, input);
    const initial = await client.callTool(input.actionId, args);
    const finalResult = await resolveMcpResultWithPolling(client, initial, config.polling, context);
    return await normalizeMcpOutput(finalResult, input, context);
  } finally {
    await client.close();
  }
}
