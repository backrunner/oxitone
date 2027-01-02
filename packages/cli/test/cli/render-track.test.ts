import { execFile } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readdir, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, beforeEach, expect, it } from "vitest";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const modules = fileURLToPath(new URL("../../node_modules", import.meta.url));
const execute = promisify(execFile);

const SOURCE = `import { Pattern, Project } from "@oxitone/core";
const project = new Project({ seed: 5 });
for (const [name, pitch] of [["Bass", 40], ["Lead", 72], ["Lead", 76]] as const) {
  const notes = [{ pitch, start: 0, duration: 1, velocity: 0.9 }];
  const track = project.addTrack(name).use(project.addChannel({ name }));
  track.add(new Pattern({ lengthBeats: 4, notes })).at({ bar: 1 });
}
export default project;
`;

let root: string;
beforeEach(async () => {
  root = await realpath(await mkdtemp(join(tmpdir(), "oxitone-cli-track-")));
  await symlink(modules, join(root, "node_modules"));
  await writeFile(join(root, "song.ts"), SOURCE);
});
afterEach(() => rm(root, { recursive: true, force: true }));

const render = (...args: string[]) =>
  execute(process.execPath, [cli, "render", "song.ts", ...args], { cwd: root, encoding: "utf8" });

it("mixes one track down by name and keeps earlier takes", async () => {
  const first = JSON.parse((await render("--track", "Bass")).stdout);
  expect(first.files).toHaveLength(1);
  expect(first.files[0].path).toBe(join(root, "song-Bass.wav"));
  expect(first.files[0].stem).toMatch(/^trk_/);
  const second = JSON.parse((await render("--track", "Bass", "--tap", "master")).stdout);
  expect(second.files[0]).toMatchObject({ path: join(root, "song-Bass-2.wav"), stem: first.files[0].stem });
  const byId = JSON.parse((await render("bass.flac", "--track", first.files[0].stem)).stdout);
  expect(byId.files[0]).toMatchObject({ format: "flac", stem: first.files[0].stem });
  expect(existsSync(join(root, "bass.flac"))).toBe(true);
}, 60_000);

it("explains unclear requests and writes nothing", async () => {
  const failure = (...args: string[]) =>
    render(...args).then(
      () => "",
      (error: { stderr: string }) => error.stderr,
    );
  expect(await failure("--track", "Lead")).toContain("Several tracks are named");
  expect(await failure("--track", "Drums")).toContain("No track");
  expect(await failure("--track", "Bass", "--stems", "tracks")).toContain("--stems");
  expect(await failure("--tap", "master")).toContain("--tap needs --track");
  expect((await readdir(root)).sort()).toEqual(["node_modules", "song.ts"]);
}, 60_000);
