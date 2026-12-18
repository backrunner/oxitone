/** Exercise a variant of the bundled song without changing the original. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const names = ["Spectrum", "Spectrogram", "Oscilloscope", "Vectorscope", "Loudness"];

export async function captureMeters({ work, demo, node, cli, app, env, capture }) {
  const run = (...args) => execFileSync(node, [cli, ...args], { cwd: work, env });
  const root = join(work, "Meter sources");
  const project = join(work, "Glass Harbor - Meters.oxi");
  run("unpack", demo, "-o", root);
  const entry = join(root, "src/song.ts");
  const original = readFileSync(entry, "utf8");
  const end = "export default project;";
  assert(original.includes(end) && !original.includes("project.master.inserts"));
  const chain = names.map((name) => {
    const settings = name === "Loudness" ? ", { historySeconds: 5 }" : "";
    return `  effectPlugin("oxitone.${name.toLowerCase()}"${settings}),`;
  });
  const score = [
    'import { effectPlugin } from "oxitone";',
    original.slice(0, original.lastIndexOf(end)).trimEnd(),
    "",
    "// Open the Master insert chain and choose a meter during playback.",
    "project.master.inserts = [",
    ...chain,
    "];",
    "",
    end,
    "",
  ];
  writeFileSync(entry, score.join("\n"));
  run("pack", root, "-o", project);
  const originalArchive = readFileSync(project);
  const images = [];
  for (const [index, name] of names.entries()) {
    const device = name.toLowerCase();
    const id = "master-" + device;
    // Start inside the chorus. Allow time for the complete waterfall and LUFS history.
    const endBeat = ["Spectrogram", "Loudness"].includes(name) ? 52 : 36;
    const log = await capture(
      id,
      [cli, "daw", project, "--viewer", app],
      {
        ...env,
        OXITONE_PREVIEW_CAPTURE_LAYOUT: "performance",
        OXITONE_PREVIEW_CAPTURE_SAVED: "1",
        OXITONE_PREVIEW_CAPTURE_BEATS: "32.." + endBeat,
        OXITONE_PREVIEW_CAPTURE_DEVICE: device,
        OXITONE_PREVIEW_APPEARANCE: index % 2 ? "light" : "dark",
      },
      { command: node },
    );
    assert(log.includes("Live analyzer signal verified on mix_master insert " + (index + 1)), log);
    images.push([id, "Master - " + name]);
  }
  assert(readFileSync(project).equals(originalArchive), "Capture modified the metered project");
  return { project, images };
}
