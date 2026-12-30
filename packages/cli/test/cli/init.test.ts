import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, it } from "vitest";
import { ProjectDocument } from "../../src/source/index.js";

const cli = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
let cwd: string;
beforeEach(() => {
  cwd = mkdtempSync(join(tmpdir(), "oxitone init-"));
});
afterEach(() => rmSync(cwd, { recursive: true, force: true }));

function run(...args: string[]) {
  return execFileSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
}

it("creates an editable source project and exports real audio and MIDI outside the workspace", async () => {
  const name = "Kai's 曲";
  const message = run("init", name);
  expect(message).toContain("  oxitone render\n");
  expect(message).toContain("cd 'Kai'\\''s 曲'");
  const root = join(cwd, name);
  expect(readFileSync(join(root, "pnpm-workspace.yaml"), "utf8")).toBe("allowBuilds:\n  esbuild: false\n");
  const entry = join(root, "src/song.ts");
  expect(JSON.parse(run("project", "check", root, "--json"))).toMatchObject({ kind: "source", ok: true });
  const doc = await ProjectDocument.open({ entry });
  try {
    expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
    expect(doc.frame?.snapshot.name).toBe(name);
    expect(doc.view.sites.some((site) => site.scope === "definition")).toBe(true);
  } finally {
    doc.close();
  }
  writeFileSync(entry, '\nconsole.log("song diagnostic");\n', { flag: "a" });
  const report = JSON.parse(run("render", entry, "song.wav"));
  expect(report.files[0].peakDbfs).toBeGreaterThan(-50);
  expect(readFileSync(join(cwd, "song.wav")).toString("ascii", 0, 4)).toBe("RIFF");
  expect(JSON.parse(run("export-midi", entry, "song.mid")).diagnostics.noteTrackCount).toBe(1);
  expect(readFileSync(join(cwd, "song.mid")).toString("ascii", 0, 4)).toBe("MThd");
}, 60_000);

it("keeps a nested project under the existing pnpm workspace's build policy", () => {
  const policy = "packages:\n  - 'songs/*'\nallowBuilds:\n  esbuild: true\n";
  const workspace = join(cwd, "pnpm-workspace.yaml");
  writeFileSync(workspace, policy);
  run("init", "songs/demo");
  expect(readdirSync(join(cwd, "songs/demo"))).not.toContain("pnpm-workspace.yaml");
  expect(readFileSync(workspace, "utf8")).toBe(policy);
});

it("rejects destinations that cannot be opened for editing before writing any starter files", () => {
  const attempt = (path: string) => {
    const result = spawnSync(process.execPath, [cli, "init", path], { cwd, encoding: "utf8" });
    expect(result.status).toBe(1);
    return JSON.parse(result.stderr);
  };
  expect(attempt("target/song").code).toBe("InvalidProject");
  expect(readdirSync(cwd)).toEqual([]);
  const parent = join(cwd, "workspace");
  const sdk = join(parent, "node_modules/oxitone");
  mkdirSync(sdk, { recursive: true });
  writeFileSync(join(sdk, "package.json"), JSON.stringify({ name: "oxitone", version: "0.0.1" }));
  expect(attempt("workspace/songs/Intro").code).toBe("ProtocolVersionUnsupported");
  expect(readdirSync(parent)).toEqual(["node_modules"]);
  const existing = join(parent, "draft");
  mkdirSync(existing);
  writeFileSync(join(existing, ".DS_Store"), "Finder");
  expect(attempt(existing).code).toBe("ProtocolVersionUnsupported");
  expect(readdirSync(existing)).toEqual([".DS_Store"]);
});

it("keeps Finder metadata in an otherwise empty folder and uses its exact title in source", () => {
  const name = 'Verse "$&" · 夜';
  const root = join(cwd, name);
  mkdirSync(root);
  const metadata = join(root, ".DS_Store");
  writeFileSync(metadata, "Finder");
  run("init", name);
  expect(readFileSync(metadata, "utf8")).toBe("Finder");
  expect(readFileSync(join(root, "src/song.ts"), "utf8")).toContain(`name: ${JSON.stringify(name)}`);
  expect(JSON.parse(readFileSync(join(root, "package.json"), "utf8")).name).toBe("verse");
});

it("defaults to the working directory and refuses to overwrite existing files or follow a target symlink", () => {
  run("init");
  const file = join(cwd, "src/song.ts");
  writeFileSync(file, "my draft");
  const retry = spawnSync(process.execPath, [cli, "init", "."], { cwd, encoding: "utf8" });
  expect(retry.status).toBe(1);
  expect(JSON.parse(retry.stderr).code).toBe("InvalidProject");
  expect(readFileSync(file, "utf8")).toBe("my draft");
  const target = mkdtempSync(join(cwd, "real-"));
  symlinkSync(target, join(cwd, "link"), "dir");
  expect(spawnSync(process.execPath, [cli, "init", "link"], { cwd }).status).toBe(1);
  expect(readdirSync(target)).toEqual([]);
});

it("ignores global SDKs but still checks a hoisted workspace SDK", () => {
  run("init", "song");
  const global = mkdtempSync(join(cwd, "global-"));
  const fake = join(global, "oxitone");
  mkdirSync(fake);
  writeFileSync(join(fake, "package.json"), JSON.stringify({ name: "oxitone", version: "0.0.1" }));
  const check = () =>
    spawnSync(process.execPath, [cli, "project", "check", "song", "--json"], {
      cwd,
      env: { ...process.env, NODE_PATH: global },
      encoding: "utf8",
    });
  expect(JSON.parse(check().stdout)).toMatchObject({ ok: true, localPackages: [] });
  symlinkSync(global, join(cwd, "node_modules"), "dir");
  expect(JSON.parse(check().stdout)).toMatchObject({ ok: false, localPackages: [{ version: "0.0.1" }] });
});

it("keeps help successful and bad usage actionable without creating files", () => {
  expect(run("--help")).toContain("oxitone create my-song\n  cd my-song\n  oxitone render\n  oxitone daw .");
  const setup = run("create", "--help");
  expect(setup).toContain("starter (4 editable notes) or empty (no tracks)");
  expect(setup).toContain("20 to 999 BPM");
  expect(run("init", "-h")).toContain("empty directory");
  expect(run("render", "--help")).toContain("--bit-depth");
  const result = spawnSync(process.execPath, [cli, "init", "song", "--force"], { cwd, encoding: "utf8" });
  expect(result.status).toBe(2);
  expect(result.stderr).toContain("Usage: oxitone init");
  expect(readdirSync(cwd)).toEqual([]);
});
