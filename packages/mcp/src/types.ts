import type { GeneratorActionKind, GeneratorFieldValue, McpServerRegistration, SourceNote } from "@oxitone/protocol";

export interface MusicalContext {
  bpm: number;
  timeSignature: [number, number];
  startBeat: number;
  durationBeats: number;
  bars: number;
  durationSeconds: number;
}

export interface GeneratorRunInput {
  actionId: string;
  actionKind: GeneratorActionKind;
  values: Record<string, GeneratorFieldValue>;
  musicalContext: MusicalContext;
  referenceAudioPath?: string;
  sourceAudioPath?: string;
}

export interface GeneratorRunContext {
  signal: AbortSignal;
  stagingDir: string;
  reportProgress?: (progress: string) => void;
}

export type GeneratorRunOutput =
  | {
      kind: "audioTakes";
      takes: { label: string; path: string; durationBeats?: number }[];
    }
  | {
      kind: "audioStems";
      label: string;
      stems: { name: string; path: string }[];
      durationBeats?: number;
    }
  | {
      kind: "pattern";
      label: string;
      lengthBeats: number;
      notes: SourceNote[];
    };

export interface GeneratorPlugin {
  executeAction(input: GeneratorRunInput, context: GeneratorRunContext): Promise<GeneratorRunOutput>;
}

/** Type-safe identity wrapper for authoring custom TypeScript generator plugin modules. */
export function defineGeneratorPlugin(plugin: GeneratorPlugin): GeneratorPlugin {
  return plugin;
}

export interface McpToolDefinition {
  name: string;
  title?: string;
  description?: string;
  inputSchema?: Record<string, unknown>;
}

export interface McpCallResult {
  content?: unknown[];
  structuredContent?: unknown;
  isError?: boolean;
}

export interface McpClientTransport {
  listTools(): Promise<McpToolDefinition[]>;
  callTool(name: string, args: Record<string, unknown>): Promise<McpCallResult>;
  close(): Promise<void>;
}

/** Built-in preset registration for Suno's official Streamable HTTP MCP endpoint. */
export function sunoMcpPreset(options?: { url?: string; bearerTokenEnv?: string }): McpServerRegistration {
  const bearerTokenEnv = options?.bearerTokenEnv ?? "SUNO_MCP_TOKEN";
  return {
    generatorId: "oxitone.suno",
    version: "1.0.0",
    displayName: "Suno MCP",
    vendor: "Suno",
    transport: {
      kind: "http",
      url: options?.url ?? "https://api.suno.com/mcp",
      ...(bearerTokenEnv ? { bearerTokenEnv } : {}),
    },
    polling: {
      statusTool: "get_task_status",
      taskIdField: "taskId",
      statusArgField: "taskId",
      statusField: "status",
      completedValues: ["complete", "completed", "succeeded", "done"],
      failedValues: ["failed", "error", "cancelled"],
      intervalMs: 2000,
      maxAttempts: 180,
    },
    actions: [
      {
        id: "generate_music",
        title: "Generate Music",
        kind: "generateAudio",
        description: "Generate audio takes synced to the selected Arrangement range.",
        acceptsSelection: true,
        acceptsReferenceAudio: true,
        fields: [
          { id: "prompt", kind: "textarea", label: "Prompt / Lyrics", required: true },
          { id: "style", kind: "text", label: "Style Tags" },
          { id: "title", kind: "text", label: "Title" },
          { id: "instrumental", kind: "toggle", label: "Instrumental", defaultToggle: false },
        ],
      },
      {
        id: "extend_music",
        title: "Extend Clip",
        kind: "transformAudio",
        description: "Continue from the selected Arrangement clip or reference audio.",
        acceptsSelection: true,
        acceptsReferenceAudio: true,
        fields: [
          { id: "prompt", kind: "textarea", label: "Continuation Prompt" },
          { id: "style", kind: "text", label: "Style Tags" },
          { id: "continueAtSeconds", kind: "number", label: "Continue At (s)", min: 0 },
        ],
      },
      {
        id: "extract_stems",
        title: "Split Stems to Tracks",
        kind: "transformAudio",
        description: "Separate vocals and instruments onto aligned Arrangement tracks.",
        acceptsSelection: false,
        acceptsReferenceAudio: false,
        fields: [
          {
            id: "mode",
            kind: "select",
            label: "Split Mode",
            options: ["all-stems", "2-stem"],
            defaultText: "all-stems",
          },
        ],
      },
    ],
  };
}
