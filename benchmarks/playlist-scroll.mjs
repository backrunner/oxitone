// Playlist scroll frame-time benchmark (UI thread; audio stays on the simulated sink), `--long` for long
// patterns and `--full` to close the dock. Build the viewer and the CLI first.
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { cpus, release, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";

const profile = process.argv.includes("--debug") ? "debug" : "release";
const full = process.argv.includes("--full");
const root = await mkdtemp(join(tmpdir(), "oxitone-scroll-bench-"));
const scenario = process.argv.includes("--long") ? "long" : "dense";
const header = `import { Pattern, Project, wavetable } from '@oxitone/core';
const project = new Project({ name: 'Scroll benchmark' });
const channels = Array.from({ length: 4 }, (_, i) =>
  project.addChannel({ name: 'Synth ' + (i + 1), instrument: wavetable({ oscA: { wave: 'triangle' } }) }));
`;
// dense: 32 Tracks of short loops (1348 clips). long: 16 Tracks mixing a 1-bar pattern looped
// 256 times, 64-bar patterns (2048 notes) looped 4 times, single 256-bar patterns (4096 notes)
// and 16-bar clips, so thumbnails carry thousands of notes per clip.
const scenarios = {
  dense: `const groove = (seed) => new Pattern({ lengthBeats: 4, notes: Array.from({ length: 16 }, (_, n) => ({
  pitch: 36 + ((n * 7 + seed * 5) % 24), start: n / 4, duration: 0.2, velocity: 0.6 })) });
for (let t = 0; t < 32; t++) {
  const track = project.addTrack('Track ' + (t + 1)).use(channels[t % channels.length]);
  const pattern = groove(t);
  if (t % 8 === 7) track.add(pattern).at({ bar: 1 }).loop(96);
  else for (let bar = 1; bar <= 96; bar += 2) track.add(pattern).at({ bar }).loop(2);
}
`,
  long: `const phrase = (bars, density, seed) => new Pattern({ lengthBeats: bars * 4,
  notes: Array.from({ length: bars * 4 * density }, (_, n) => ({
    pitch: 36 + ((n * 7 + seed * 5) % 36), start: n / density, duration: 0.9 / density, velocity: 0.6 })) });
for (let t = 0; t < 16; t++) {
  const track = project.addTrack('Track ' + (t + 1)).use(channels[t % channels.length]);
  if (t % 4 === 0) track.add(phrase(1, 4, t)).at({ bar: 1 }).loop(256);
  else if (t % 4 === 1) track.add(phrase(64, 8, t)).at({ bar: 1 }).loop(4);
  else if (t % 4 === 2) track.add(phrase(256, 4, t)).at({ bar: 1 });
  else { const pattern = phrase(16, 4, t); for (let bar = 1; bar <= 256; bar += 16) track.add(pattern).at({ bar }); }
}
`,
};
const song = header + scenarios[scenario] + "export default project;\n";
try {
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../packages/core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  const entry = join(root, "song.ts");
  await writeFile(entry, song);
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.startsWith("OXITONE_PREVIEW_CAPTURE")),
  );
  const { stderr } = await promisify(execFile)(
    process.execPath,
    ["packages/cli/dist/index.js", "daw", entry, "--viewer", resolve(`target/${profile}/Oxitone Preview.app`)],
    {
      env: {
        ...env,
        OXITONE_PREVIEW_CAPTURE: join(root, "unused.png"),
        OXITONE_PREVIEW_CAPTURE_SCROLL: "1",
        OXITONE_PREVIEW_CAPTURE_SCROLL_FULL: full ? "1" : "0",
        OXITONE_PREVIEW_CAPTURE_SIZE: "1440x920",
      },
      timeout: 600_000,
      maxBuffer: 4 * 1024 * 1024,
    },
  );
  const results = stderr
    .split("\n")
    .filter((line) => line.startsWith("Playlist scroll benchmark:"))
    .map((line) =>
      Object.fromEntries(
        [...line.matchAll(/(\w+)=(\S+?)(ms)?(?=\s|$)/g)].map(([, key, value, ms]) => [
          ms ? `${key}Ms` : key,
          Number.isNaN(Number(value)) ? value : Number(value),
        ]),
      ),
    );
  if (results.length !== 3) throw new Error(stderr);
  const machine = { cpu: cpus()[0]?.model, osRelease: release(), arch: process.arch, node: process.version };
  console.log(
    JSON.stringify(
      {
        schema: "oxitone.playlist-scroll-benchmark.v1",
        scenario,
        profile,
        dock: full ? "closed" : "default",
        machine,
        results,
      },
      null,
      2,
    ),
  );
} finally {
  await rm(root, { recursive: true, force: true });
}
