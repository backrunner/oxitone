import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { deflateSync } from "node:zlib";
import { afterEach, beforeEach, expect, it } from "vitest";
import { packProject, unpackProject } from "../../src/source/index.js";
import { publishArchive } from "../../src/source/archive/pack.js";
import { encodeIndex } from "../../src/source/archive/format.js";

let root: string;
let source: string;
let output: string;
let archive: string;
const manifest = (plugins = {}) => JSON.stringify({ formatVersion: 1, entry: "song.ts", plugins });
function file(name: string, data = "payload") {
  const path = join(source, name);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, data);
}

beforeEach(() => {
  root = realpathSync(mkdtempSync(join(tmpdir(), "oxi-project-packages-")));
  source = join(root, "Project");
  archive = source + ".oxi";
  output = join(root, "Restored");
  file("song.ts", "throw new Error('no evaluation');");
  file("oxitone.json", manifest());
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

it("retains declared OXP files and unpacked bundles inside output directories, without other build products", async () => {
  file(
    "oxitone.json",
    manifest({
      directories: ["./target/", "out/build/plugins"],
      dependencies: { "test.voice": { scope: "project", version: "1.0.0", path: "dist/native/voice.oxp" } },
    }),
  );
  const selected = [
    "target/test.filter.oxp",
    "target/test.pad.oxp/manifest.json",
    "target/test.pad.oxp/targets/mac/binary",
    "out/build/plugins/test.room.oxp",
    "dist/native/voice.oxp",
  ];
  const omitted = [
    "target/local.wav",
    "target/debug/test.other.oxp",
    "target/test.pad.oxp/.env",
    "out/build/log",
    "out/build/plugins/local.so",
    "dist/native/extra.oxp",
    "dist/build.json",
    "ignored/target/plugin.oxp",
  ];
  for (const path of [...selected, ...omitted]) file(path, path);
  await packProject(source);
  await unpackProject(archive, output);
  for (const path of selected) expect(readFileSync(join(output, path), "utf8")).toBe(path);
  for (const path of omitted) expect(existsSync(join(output, path))).toBe(false);
  const copy = await packProject(output);
  expect(readFileSync(copy)).toEqual(readFileSync(archive));
});

it("uses the current manifest draft for Save a Copy and preserves the original", async () => {
  const original = manifest({ directories: ["target"] });
  file("oxitone.json", original);
  file("target/old.oxp");
  file("dist/new.oxp");
  const drafts = new Map([[join(source, "oxitone.json"), manifest({ directories: ["dist"] })]]);
  await publishArchive(source, archive, { drafts, check: async () => {} });
  await unpackProject(archive, output);
  expect(readFileSync(join(source, "oxitone.json"), "utf8")).toBe(original);
  expect(existsSync(join(output, "target"))).toBe(false);
  expect(readFileSync(join(output, "dist/new.oxp"), "utf8")).toBe("payload");
});

it("does not follow links along output paths or inside plugins", async () => {
  file("oxitone.json", manifest({ directories: ["target"] }));
  file("somewhere/test.pad.oxp");
  const target = join(source, "target");
  symlinkSync(join(source, "somewhere"), target, "dir");
  await expect(packProject(source)).rejects.toMatchObject({ code: "InvalidProject" });
  rmSync(target);
  mkdirSync(target);
  symlinkSync(join(source, "somewhere/test.pad.oxp"), join(target, "test.pad.oxp"));
  await expect(packProject(source)).rejects.toMatchObject({ code: "InvalidProject" });
  expect(existsSync(archive)).toBe(false);
});

it("never follows a manifest exception into a dependency cache or credentials folder", async () => {
  file("oxitone.json", manifest({ directories: ["node_modules/target", ".ssh", "build/.git"] }));
  file("node_modules/target/voice.oxp");
  file(".ssh/private.oxp");
  file("build/.git/index.oxp");
  await packProject(source);
  await unpackProject(archive, output);
  for (const path of ["node_modules", ".ssh", "build/.git"]) expect(existsSync(join(output, path))).toBe(false);
});

it("bounds a declared plugin branch before walking its parents", async () => {
  file("oxitone.json", manifest({ directories: ["target/" + "a/".repeat(64)] }));
  await expect(packProject(source)).rejects.toMatchObject({ code: "BudgetExceeded" });
  expect(existsSync(archive)).toBe(false);
});

it("rejects undeclared output paths in a checksum-valid input before publishing any files", async () => {
  for (const [plugins, leaf] of [
    [{}, "voice.oxp"],
    [{ directories: ["target"] }, "render.wav"],
  ] as const) {
    const config = Buffer.from(manifest(plugins));
    const header = encodeIndex([
      { path: "oxitone.json", kind: "file", bytes: config.length },
      { path: "song.ts", kind: "file", bytes: 0 },
      { path: "target", kind: "directory", bytes: 0 },
      { path: "target/" + leaf, kind: "file", bytes: 1 },
    ]);
    const payload = Buffer.concat([header, deflateSync(Buffer.concat([config, Buffer.from("x")]))]);
    const bytes = Buffer.concat([payload, createHash("sha256").update(payload).digest()]);
    writeFileSync(archive, bytes);
    await expect(unpackProject(archive, output)).rejects.toThrow("undeclared build output");
    expect(readFileSync(archive)).toEqual(bytes);
    expect(existsSync(output)).toBe(false);
    expect(readdirSync(root).some((p) => p.startsWith(".oxitone-archive-"))).toBe(false);
  }
});
