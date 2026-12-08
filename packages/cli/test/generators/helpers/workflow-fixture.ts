import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "vitest";
import { ProjectDocument } from "../../../src/source/index.js";

function wavBytes(seconds = 0.1): Buffer {
  const frames = Math.round(48_000 * seconds);
  const data = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++) {
    data.writeInt16LE(Math.round(Math.sin(i / 24) * 8000), i * 2);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(48_000, 24);
  header.writeUInt32LE(96_000, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

export async function waitFor<T>(fn: () => T | undefined, timeoutMs = 10_000): Promise<T> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const value = fn();
    if (value !== undefined) return value;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error("Timed out waiting for generator job completion");
}

export async function createDawFixture(cleanup: (() => Promise<unknown>)[]) {
  const root = await mkdtemp(join(tmpdir(), "oxitone-gen-daw-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  await symlink(
    fileURLToPath(new URL("../../../../protocol", import.meta.url)),
    join(root, "node_modules/@oxitone/protocol"),
    "dir",
  );
  const previousConfig = process.env.OXITONE_MCP_CONFIG;
  const userConfig = join(root, "user-mcp.json");
  process.env.OXITONE_MCP_CONFIG = userConfig;
  cleanup.push(async () => {
    if (previousConfig === undefined) delete process.env.OXITONE_MCP_CONFIG;
    else process.env.OXITONE_MCP_CONFIG = previousConfig;
  });

  const mediaDir = join(root, "mcp-media");
  await mkdir(mediaDir, { recursive: true });
  const padWav = join(mediaDir, "pad.wav");
  const drumsWav = join(mediaDir, "drums.wav");
  const bassWav = join(mediaDir, "bass.wav");
  await writeFile(padWav, wavBytes(2.0));
  await writeFile(drumsWav, wavBytes(2.0));
  await writeFile(bassWav, wavBytes(2.0));

  const mcpServer = join(root, "mcp-server.mjs");
  await writeFile(
    mcpServer,
    `
import { createInterface } from "node:readline";
import { statSync } from "node:fs";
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
            name: "suno_generate",
            title: "Generate Audio",
            inputSchema: {
              type: "object",
              required: ["prompt"],
              properties: {
                prompt: { type: "string", maxLength: 500 },
                bpm: { type: "number" },
                durationBeats: { type: "number" },
                referenceAudioPath: { type: "string" }
              }
            }
          },
          {
            name: "split_stems",
            title: "Split Stems",
            inputSchema: {
              type: "object",
              properties: {
                sourceAudioPath: { type: "string" },
                mode: { type: "string", enum: ["2-stem", "all-stems"] }
              }
            }
          },
          {
            name: "slow_wait",
            title: "Slow Task",
            inputSchema: { type: "object", properties: {} }
          }
        ]
      }
    }) + "\\n");
  } else if (msg.method === "tools/call") {
    const { name, arguments: args } = msg.params;
    if (name === "suno_generate") {
      if (!args.referenceAudioPath || statSync(args.referenceAudioPath).size <= 44) {
        process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { isError: true, content: [{ type: "text", text: "missing ref bounce" }] } }) + "\\n");
        return;
      }
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioTakes",
            takes: [{ label: \`Pad-\${args.bpm}\`, path: ${JSON.stringify(padWav)}, durationBeats: args.durationBeats }]
          }
        }
      }) + "\\n");
    } else if (name === "split_stems") {
      if (!args.sourceAudioPath || statSync(args.sourceAudioPath).size <= 44) {
        process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { isError: true, content: [{ type: "text", text: "missing source clip" }] } }) + "\\n");
        return;
      }
      process.stdout.write(JSON.stringify({
        jsonrpc: "2.0",
        id: msg.id,
        result: {
          structuredContent: {
            kind: "audioStems",
            label: "Split Stems",
            stems: [
              { name: "Drums", path: ${JSON.stringify(drumsWav)} },
              { name: "Bass", path: ${JSON.stringify(bassWav)} }
            ]
          }
        }
      }) + "\\n");
    } else if (name === "slow_wait") {
      setTimeout(() => {}, 10_000);
    }
  }
});
`,
  );

  await writeFile(join(root, "package.json"), JSON.stringify({ name: "song" }));

  const entry = join(root, "song.ts");
  await writeFile(
    entry,
    "import { Project, chord } from '@oxitone/core'; const p = new Project(); p.setTempo(125); const ch = p.addChannel(); p.addTrack('Lead').use(ch).pattern(chord(60, 'major')).at({ bar: 1 }); export default p;\n",
  );
  const doc = await ProjectDocument.open({ entry, projectRoot: root });
  cleanup.push(async () => doc.close());
  expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
  return { root, entry, doc, mcpServer };
}
