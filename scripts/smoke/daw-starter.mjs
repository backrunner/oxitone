import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, symlinkSync, unlinkSync } from "node:fs";
import { dirname, join } from "node:path";

// Check generated TypeScript against the relocated SDK after testing the
// no-install path. The temporary link never enters the source archive.
function verifyTypes({ folder, cli, node, env }) {
  const modules = join(dirname(dirname(cli)), "node_modules");
  const link = join(folder, "node_modules");
  symlinkSync(modules, link, "dir");
  try {
    execFileSync(node, [join(modules, "typescript/bin/tsc"), "--noEmit", "--project", folder], {
      cwd: folder,
      env,
      stdio: "inherit",
    });
  } finally {
    unlinkSync(link);
  }
}

export async function exerciseStarter({ capture, node, cli, work, env }) {
  for (const [name, project, size] of [
    ["folder", "Folder", "1060x720"],
    ["starter-archive", "音符 & Keys.oxi", "1440x920"],
  ]) {
    const path = join(work, project);
    const log = await capture(name, ["--create", path], {
      OXITONE_PREVIEW_CAPTURE_STARTER: path,
      OXITONE_PREVIEW_CAPTURE_REVISION: "2",
      OXITONE_PREVIEW_CAPTURE_SIZE: size,
    });
    assert(log.includes("Starter round trip verified at 148 BPM"), log);
    assert(log.includes("Code and browser sidebars fit the workspace"), log);
    assert(log.includes("Narrow piano zoom and Escape verified"), log);
    assert(log.includes("Source diagnostic opened the correct tab and UTF-8 caret"), log);
    assert(log.includes("Editor conflict choices and removal recovery verified"), log);
    assert(log.includes("New Pattern verified before and after placement"), log);
    assert(log.includes("Starter save queued before closing"), log);
    const packed = path.endsWith(".oxi");
    const folder = packed ? join(work, "unpacked-starter") : path;
    const run = (...args) => execFileSync(node, [cli, ...args], { cwd: work, env });
    if (packed) run("unpack", path, "-o", folder);
    const song = join(folder, "src/song.ts");
    const code = readFileSync(song, "utf8");
    assert(code.endsWith("// saved on close\n") && !code.includes("// superseded"));
    assert(code.includes("pitch: 62") && !code.includes("pitch: 60") && !code.includes(".edit("));
    assert(code.includes("pitch: 66") && code.includes("// second phrase") && !code.includes("patternNotes"));
    assert(code.includes('from "./part-1.js"') && code.includes("setTempo(bpm)"));
    assert.equal(readFileSync(join(folder, "src/part-1.ts"), "utf8"), "export const bpm = 148;\n");
    assert(!existsSync(join(folder, "src/part-2.ts")));
    assert(!code.includes("// still typing") && !code.includes("// from the DAW"));
    const midi = join(work, name + ".mid");
    run("export-midi", song, midi);
    const data = readFileSync(midi);
    const marker = data.indexOf(Buffer.from([0xff, 0x51, 3]));
    assert(marker > 0 && Math.abs(60_000_000 / data.readUIntBE(marker + 3, 3) - 148) < 0.001);
    assert(data.includes(Buffer.from([0x90, 62])), "First MIDI note reflects the piano edit");
    assert(data.includes(Buffer.from([0x90, 66])), "The newly placed Pattern contains the hand-edited note");
    verifyTypes({ folder, cli, node, env });
    console.log("Verified saved " + name + " entry, linked module, SDK types and independent MIDI export");
  }
}
