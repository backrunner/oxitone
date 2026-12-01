import type { GeneratorAction, GeneratorActionKind, GeneratorField } from "@oxitone/protocol";
import type { GeneratorRunInput, McpToolDefinition } from "./types.js";

const CONTEXT_FIELDS = new Set([
  "bpm",
  "tempo",
  "timeSignature",
  "startBeat",
  "durationBeats",
  "bars",
  "durationSeconds",
  "referenceAudioPath",
  "sourceAudioPath",
]);

function inferActionKind(
  name: string,
  description: string | undefined,
  properties: Record<string, unknown>,
): GeneratorActionKind {
  const haystack = `${name} ${description ?? ""}`.toLowerCase();
  if (/(pattern|midi|notes|melody|chord|arp)/.test(haystack) && !/(stem|audio|wav|vocal)/.test(haystack)) {
    return "generatePattern";
  }
  if (
    "sourceAudioPath" in properties ||
    "audioUrl" in properties ||
    /(stem|extend|remix|cover|split|transform|extract)/.test(haystack)
  ) {
    return "transformAudio";
  }
  return "generateAudio";
}

function mapSchemaField(id: string, schema: Record<string, unknown>, required: boolean): GeneratorField | undefined {
  if (!id || id.length > 128 || CONTEXT_FIELDS.has(id)) return undefined;
  const label = (typeof schema.title === "string" && schema.title.trim()) || id;
  const type = schema.type;
  if (type === "boolean") {
    return {
      id,
      kind: "toggle",
      label: label.slice(0, 128),
      ...(required ? { required: true } : {}),
      ...(typeof schema.default === "boolean" ? { defaultToggle: schema.default } : {}),
    };
  }
  if (type === "number" || type === "integer") {
    const min = typeof schema.minimum === "number" && Number.isFinite(schema.minimum) ? schema.minimum : undefined;
    const max = typeof schema.maximum === "number" && Number.isFinite(schema.maximum) ? schema.maximum : undefined;
    const defaultNumber =
      typeof schema.default === "number" && Number.isFinite(schema.default) ? schema.default : undefined;
    return {
      id,
      kind: "number",
      label: label.slice(0, 128),
      ...(required ? { required: true } : {}),
      ...(defaultNumber === undefined ? {} : { defaultNumber }),
      ...(min === undefined ? {} : { min }),
      ...(max === undefined ? {} : { max }),
    };
  }
  if (Array.isArray(schema.enum)) {
    const options = schema.enum
      .filter((item): item is string => typeof item === "string" && item.length > 0 && item.length <= 128)
      .slice(0, 64);
    if (options.length > 0) {
      const defaultText =
        typeof schema.default === "string" && options.includes(schema.default) ? schema.default : undefined;
      return {
        id,
        kind: "select",
        label: label.slice(0, 128),
        ...(required ? { required: true } : {}),
        options,
        ...(defaultText === undefined ? {} : { defaultText }),
      };
    }
  }
  const maxLength = typeof schema.maxLength === "number" ? schema.maxLength : undefined;
  const textarea = /(prompt|lyric|description|notes)/i.test(id) || (maxLength !== undefined && maxLength >= 256);
  const defaultText = typeof schema.default === "string" ? schema.default.slice(0, 4096) : undefined;
  return {
    id,
    kind: textarea ? "textarea" : "text",
    label: label.slice(0, 128),
    ...(required ? { required: true } : {}),
    ...(defaultText === undefined ? {} : { defaultText }),
  };
}

/** Project MCP tools/list metadata into bounded DAW actions and declarative form fields. */
export function toolsToGeneratorActions(tools: readonly McpToolDefinition[]): GeneratorAction[] {
  const actions: GeneratorAction[] = [];
  for (const tool of tools) {
    if (!tool.name || tool.name.length > 128) continue;
    const schema = tool.inputSchema ?? {};
    const properties =
      typeof schema.properties === "object" && schema.properties !== null
        ? (schema.properties as Record<string, unknown>)
        : {};
    const requiredSet = new Set(
      Array.isArray(schema.required) ? schema.required.filter((item): item is string => typeof item === "string") : [],
    );
    const kind = inferActionKind(tool.name, tool.description, properties);
    const fields: GeneratorField[] = [];
    for (const [key, prop] of Object.entries(properties)) {
      if (typeof prop !== "object" || prop === null) continue;
      const mapped = mapSchemaField(key, prop as Record<string, unknown>, requiredSet.has(key));
      if (mapped) fields.push(mapped);
      if (fields.length >= 32) break;
    }
    const title = ((tool.title ?? tool.name).trim() || tool.name).slice(0, 128);
    actions.push({
      id: tool.name,
      title,
      kind,
      ...(tool.description ? { description: tool.description.slice(0, 512) } : {}),
      acceptsSelection:
        kind === "generateAudio" ||
        kind === "generatePattern" ||
        ["bpm", "tempo", "durationBeats", "bars", "durationSeconds", "startBeat"].some((key) => key in properties),
      acceptsReferenceAudio: "referenceAudioPath" in properties,
      fields,
    });
    if (actions.length >= 64) break;
  }
  return actions;
}

/** Merge user form inputs with DAW timeline/audio context fields declared by the tool schema. */
export function buildMcpToolArguments(
  toolSchema: Record<string, unknown> | undefined,
  input: GeneratorRunInput,
): Record<string, unknown> {
  const properties =
    typeof toolSchema?.properties === "object" && toolSchema.properties !== null
      ? (toolSchema.properties as Record<string, unknown>)
      : undefined;
  const args: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(input.values)) {
    if (!properties || key in properties || toolSchema?.additionalProperties !== false) {
      args[key] = value;
    }
  }
  const contextEntries: [string, unknown][] = [
    ["bpm", input.musicalContext.bpm],
    ["tempo", input.musicalContext.bpm],
    ["timeSignature", input.musicalContext.timeSignature],
    ["startBeat", input.musicalContext.startBeat],
    ["durationBeats", input.musicalContext.durationBeats],
    ["bars", input.musicalContext.bars],
    ["durationSeconds", input.musicalContext.durationSeconds],
    ...(input.referenceAudioPath === undefined
      ? []
      : [["referenceAudioPath", input.referenceAudioPath] as [string, unknown]]),
    ...(input.sourceAudioPath === undefined ? [] : [["sourceAudioPath", input.sourceAudioPath] as [string, unknown]]),
  ];
  for (const [key, value] of contextEntries) {
    if (properties ? key in properties : toolSchema?.additionalProperties !== false) {
      args[key] = value;
    }
  }
  return args;
}
