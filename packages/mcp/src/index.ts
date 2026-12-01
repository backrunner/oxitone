export { inspectMcpServer, executeMcpAction } from "./client.js";
export { toolsToGeneratorActions, buildMcpToolArguments } from "./schema-bridge.js";
export { defineGeneratorPlugin, sunoMcpPreset } from "./types.js";
export type {
  MusicalContext,
  GeneratorRunInput,
  GeneratorRunContext,
  GeneratorRunOutput,
  GeneratorPlugin,
  McpToolDefinition,
  McpCallResult,
  McpClientTransport,
} from "./types.js";
export type {
  GeneratorAction,
  GeneratorActionKind,
  GeneratorCatalogEntry,
  GeneratorField,
  GeneratorFieldValue,
  GeneratorInstallManifest,
  GeneratorManifestEntry,
  McpPollingSpec,
  McpServerRegistration,
  McpTransportSpec,
} from "@oxitone/protocol";
