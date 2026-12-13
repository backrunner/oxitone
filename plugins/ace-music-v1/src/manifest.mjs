export const PLUGIN_ID = "oxitone.ace-music-v1";
export const PLUGIN_VERSION = "0.1.0";
export const PLUGIN_DISPLAY_NAME = "ACE Music V1 (Local MLX)";
export const PLUGIN_VENDOR = "Oxitone";
export const DEFAULT_DAEMON_HOST = "127.0.0.1";
export const DEFAULT_DAEMON_PORT = 23766;

export const STEM_MODES = ["12-stem", "16-stem", "4-stem", "2-stem"];
export const AUTO_STEM_MODES = ["off", ...STEM_MODES];

export const POLLING_SPEC = {
  statusTool: "get_task_status",
  taskIdField: "taskId",
  statusArgField: "taskId",
  statusField: "status",
  completedValues: ["complete", "completed", "succeeded", "done"],
  failedValues: ["failed", "error", "cancelled"],
  intervalMs: 400,
  maxAttempts: 600,
};

export const GENERATOR_ACTIONS = [
  {
    id: "generate_music",
    title: "Generate Song / Loop",
    kind: "generateAudio",
    description:
      "Generate 48 kHz stereo WAV songs, loops, or multi-track arrangements synced to the DAW selection using Apple Silicon MLX.",
    acceptsSelection: true,
    acceptsReferenceAudio: true,
    fields: [
      {
        id: "prompt",
        kind: "textarea",
        label: "Style & Instrumentation Prompt",
        required: true,
      },
      {
        id: "lyrics",
        kind: "textarea",
        label: "Lyrics (optional [Verse] / [Chorus] tags)",
      },
      {
        id: "abcScore",
        kind: "textarea",
        label: "ABC Melody / Chord Score (optional)",
      },
      {
        id: "instrumental",
        kind: "toggle",
        label: "Instrumental Only",
        defaultToggle: false,
      },
      {
        id: "autoSplitStems",
        kind: "select",
        label: "Output Mode / Auto-Split Stems",
        options: AUTO_STEM_MODES,
        defaultText: "off",
      },
      {
        id: "pruneSilentStems",
        kind: "toggle",
        label: "Skip Silent Stem Tracks (<-60 dBFS)",
        defaultToggle: true,
      },
      {
        id: "precision",
        kind: "select",
        label: "MLX LM Precision",
        options: ["4-bit", "8-bit"],
        defaultText: "4-bit",
      },
      {
        id: "loopDepth",
        kind: "select",
        label: "Looped Transformer Depth",
        options: ["2", "1", "3"],
        defaultText: "2",
      },
      {
        id: "seed",
        kind: "number",
        label: "Seed (-1 for random)",
        defaultNumber: -1,
        min: -1,
        max: 2147483647,
      },
    ],
  },
  {
    id: "split_stems",
    title: "Split Stems (Suno 12 / 16)",
    kind: "transformAudio",
    description:
      "Demix the selected Arrangement WAV clip into phase-conserving Suno 12-stem or 16-stem (+Drum Kit) tracks via MLX RoFormer.",
    acceptsSelection: false,
    acceptsReferenceAudio: false,
    fields: [
      {
        id: "mode",
        kind: "select",
        label: "Stem Breakdown",
        options: STEM_MODES,
        defaultText: "12-stem",
      },
      {
        id: "pruneSilentStems",
        kind: "toggle",
        label: "Skip Silent Stem Tracks (<-60 dBFS)",
        defaultToggle: true,
      },
      {
        id: "preserveMixResidual",
        kind: "toggle",
        label: "Exact Mix Conservation (FX / Other Residual)",
        defaultToggle: true,
      },
    ],
  },
  {
    id: "retake_music",
    title: "Retake / Variation",
    kind: "transformAudio",
    description:
      "Generate a fresh musical variation or continuation aligned to the selected clip's BPM and bar length.",
    acceptsSelection: true,
    acceptsReferenceAudio: true,
    fields: [
      {
        id: "prompt",
        kind: "textarea",
        label: "Variation Style Prompt",
        required: true,
      },
      {
        id: "lyrics",
        kind: "textarea",
        label: "Lyrics (optional)",
      },
      {
        id: "instrumental",
        kind: "toggle",
        label: "Instrumental Only",
        defaultToggle: false,
      },
      {
        id: "seed",
        kind: "number",
        label: "Seed (-1 for random)",
        defaultNumber: -1,
        min: -1,
        max: 2147483647,
      },
    ],
  },
];

export const MCP_TOOLS = [
  {
    name: "generate_music",
    title: "Generate Song / Loop",
    description: GENERATOR_ACTIONS[0].description,
    inputSchema: {
      type: "object",
      required: ["prompt"],
      properties: {
        prompt: { type: "string", title: "Style & Instrumentation Prompt", maxLength: 4096 },
        lyrics: { type: "string", title: "Lyrics (optional [Verse] / [Chorus] tags)", maxLength: 8192 },
        abcScore: { type: "string", title: "ABC Melody / Chord Score (optional)", maxLength: 8192 },
        instrumental: { type: "boolean", title: "Instrumental Only", default: false },
        autoSplitStems: {
          type: "string",
          title: "Output Mode / Auto-Split Stems",
          enum: AUTO_STEM_MODES,
          default: "off",
        },
        pruneSilentStems: { type: "boolean", title: "Skip Silent Stem Tracks (<-60 dBFS)", default: true },
        precision: { type: "string", title: "MLX LM Precision", enum: ["4-bit", "8-bit"], default: "4-bit" },
        loopDepth: { type: "string", title: "Looped Transformer Depth", enum: ["2", "1", "3"], default: "2" },
        seed: { type: "integer", title: "Seed (-1 for random)", default: -1, minimum: -1, maximum: 2147483647 },
        bpm: { type: "number" },
        timeSignature: { type: "array", items: { type: "number" } },
        startBeat: { type: "number" },
        durationBeats: { type: "number" },
        bars: { type: "number" },
        durationSeconds: { type: "number" },
        referenceAudioPath: { type: "string" },
      },
    },
  },
  {
    name: "split_stems",
    title: "Split Stems (Suno 12 / 16)",
    description: GENERATOR_ACTIONS[1].description,
    inputSchema: {
      type: "object",
      properties: {
        mode: { type: "string", title: "Stem Breakdown", enum: STEM_MODES, default: "12-stem" },
        pruneSilentStems: { type: "boolean", title: "Skip Silent Stem Tracks (<-60 dBFS)", default: true },
        preserveMixResidual: {
          type: "boolean",
          title: "Exact Mix Conservation (FX / Other Residual)",
          default: true,
        },
        bpm: { type: "number" },
        durationBeats: { type: "number" },
        durationSeconds: { type: "number" },
        sourceAudioPath: { type: "string" },
      },
    },
  },
  {
    name: "retake_music",
    title: "Retake / Variation",
    description: GENERATOR_ACTIONS[2].description,
    inputSchema: {
      type: "object",
      required: ["prompt"],
      properties: {
        prompt: { type: "string", title: "Variation Style Prompt", maxLength: 4096 },
        lyrics: { type: "string", title: "Lyrics (optional)", maxLength: 8192 },
        instrumental: { type: "boolean", title: "Instrumental Only", default: false },
        seed: { type: "integer", title: "Seed (-1 for random)", default: -1, minimum: -1, maximum: 2147483647 },
        bpm: { type: "number" },
        timeSignature: { type: "array", items: { type: "number" } },
        durationBeats: { type: "number" },
        durationSeconds: { type: "number" },
        sourceAudioPath: { type: "string" },
        referenceAudioPath: { type: "string" },
      },
    },
  },
];
