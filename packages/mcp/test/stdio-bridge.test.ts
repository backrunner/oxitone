import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { mcpServerRegistrationSchema } from "@oxitone/protocol";
import { executeMcpAction, inspectMcpServer, sunoMcpPreset } from "../src/index.js";
import { createTempDirRegistry, minimalWavBytes } from "./helpers.js";

const temps = createTempDirRegistry();
afterEach(async () => temps.cleanup());

it("builds a valid Suno MCP preset registration", () => {
  const preset = mcpServerRegistrationSchema.parse(sunoMcpPreset());
  expect(preset.generatorId).toBe("oxitone.suno");
  expect(preset.transport).toEqual({
    kind: "http",
    url: "https://api.suno.com/mcp",
    bearerTokenEnv: "SUNO_MCP_TOKEN",
  });
  expect(preset.actions?.map((action) => action.kind)).toEqual(["generateAudio", "transformAudio", "transformAudio"]);
});

it("inspects stdio MCP tools and executes audio, stem, pattern, and abort flows", async () => {
  const dir = await temps.make("oxitone-mcp-stdio-");
  const stagingDir = join(dir, "staging");
  const mediaDir = join(dir, "media");
  await mkdir(stagingDir, { recursive: true });
  await mkdir(mediaDir, { recursive: true });
  const takeWav = join(mediaDir, "pad.wav");
  const stemDrums = join(mediaDir, "drums.wav");
  const stemBass = join(mediaDir, "bass.wav");
  await writeFile(takeWav, minimalWavBytes());
  await writeFile(stemDrums, minimalWavBytes());
  await writeFile(stemBass, minimalWavBytes());

  const serverScript = join(dir, "stdio-mcp.mjs");
  await writeFile(
    serverScript,
    `
import { createInterface } from "node:readline";
const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: "2025-03-26", capabilities: { tools: {} } } }) + "\\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({
      jsonrpc: "2.0",
      id: msg.id,
      result: {
        tools: [
          {
            name: "generate_pad",
            title: "Generate Pad",
            inputSchema: {
              type: "object",
              required: ["prompt"],
              properties: {
                prompt: { type: "string", maxLength: 512 },
                warmth: { type: "number", minimum: 0, maximum: 1, default: 0.5 },
                bpm: { type: "number" },
                durationBeats: { type: "number" },
                referenceAudioPath: { type: "string" }
              },
              additionalProperties: false
            }
          },
          {
            name: "split_audio_stems",
            title: "Split Audio Stems",
            inputSchema: {
              type: "object",
              properties: {
                sourceAudioPath: { type: "string" },
                mode: { type: "string", enum: ["2-stem", "all-stems"], default: "all-stems" }
              }
            }
          },
          {
            name: "generate_chord_pattern",
            title: "Generate Chord Pattern",
            inputSchema: {
              type: "object",
              properties: {
                root: { type: "string", default: "C" },
                bars: { type: "number" }
              }
            }
          },
          {
            name: "slow_tool",
            inputSchema: { type: "object", properties: {} }
          }
        ]
      }
    }) + "\\n");
  } else if (msg.method === "tools/call") {
    const { name, arguments: args } = msg.params;
    if (name === "generate_pad") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioTakes",
            takes: [{ label: \`Pad@\${args.bpm}\`, path: ${JSON.stringify(takeWav)}, durationBeats: args.durationBeats }]
          }
        }
      }) + "\\n");
    } else if (name === "split_audio_stems") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioStems",
            label: "Stems",
            stems: [
              { name: "Drums", path: ${JSON.stringify(stemDrums)} },
              { name: "Bass", path: ${JSON.stringify(stemBass)} }
            ]
          }
        }
      }) + "\\n");
    } else if (name === "generate_chord_pattern") {
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          content: [{
            type: "text",
            text: JSON.stringify({
              kind: "pattern",
              label: \`Chords-\${args.root}\`,
              lengthBeats: 4,
              notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }]
            })
          }]
        }
      }) + "\\n");
    } else if (name === "slow_tool") {
      setTimeout(() => {}, 10_000);
    }
  }
});
`,
  );

  const transport = { kind: "stdio" as const, command: process.execPath, args: [serverScript] };
  const actions = await inspectMcpServer(transport, new AbortController().signal);
  expect(actions.map((a) => [a.id, a.kind, a.acceptsReferenceAudio])).toEqual([
    ["generate_pad", "generateAudio", true],
    ["split_audio_stems", "transformAudio", false],
    ["generate_chord_pattern", "generatePattern", false],
    ["slow_tool", "generateAudio", false],
  ]);
  expect(actions[0]!.fields.map((f) => [f.id, f.kind])).toEqual([
    ["prompt", "textarea"],
    ["warmth", "number"],
  ]);

  const musicalContext = {
    bpm: 124,
    timeSignature: [4, 4] as [number, number],
    startBeat: 4,
    durationBeats: 8,
    bars: 2,
    durationSeconds: (8 * 60) / 124,
  };

  const audioResult = await executeMcpAction(
    { transport },
    {
      actionId: "generate_pad",
      actionKind: "generateAudio",
      values: { prompt: "warm pad", warmth: 0.7 },
      musicalContext,
      referenceAudioPath: takeWav,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(audioResult.kind).toBe("audioTakes");
  if (audioResult.kind === "audioTakes") {
    expect(audioResult.takes[0]!.label).toBe("Pad@124");
    expect((await readFile(audioResult.takes[0]!.path)).equals(minimalWavBytes())).toBe(true);
  }

  const stemResult = await executeMcpAction(
    { transport },
    {
      actionId: "split_audio_stems",
      actionKind: "transformAudio",
      values: { mode: "2-stem" },
      musicalContext,
      sourceAudioPath: takeWav,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(stemResult.kind).toBe("audioStems");
  if (stemResult.kind === "audioStems") {
    expect(stemResult.stems.map((s) => s.name)).toEqual(["Drums", "Bass"]);
  }

  const patternResult = await executeMcpAction(
    { transport },
    {
      actionId: "generate_chord_pattern",
      actionKind: "generatePattern",
      values: { root: "F" },
      musicalContext,
    },
    { signal: new AbortController().signal, stagingDir },
  );
  expect(patternResult).toEqual({
    kind: "pattern",
    label: "Chords-F",
    lengthBeats: 4,
    notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }],
  });

  const abortController = new AbortController();
  const slowPromise = executeMcpAction(
    { transport },
    { actionId: "slow_tool", actionKind: "generateAudio", values: {}, musicalContext },
    { signal: abortController.signal, stagingDir },
  );
  setTimeout(() => abortController.abort(), 50);
  await expect(slowPromise).rejects.toThrow(/cancelled|exited|aborted/);
});
