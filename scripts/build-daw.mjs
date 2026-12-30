/** Build a relocatable, ad-hoc signed macOS document app for the current architecture. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  globSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { writeCargoLicenseNotices } from "./release/license-notices.mjs";
import { stageCliTree } from "./release/stage-cli-tree.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));
const profile = process.argv.includes("--debug") ? "debug" : "release";
const { arch } = process;
assert.equal(process.platform, "darwin", "Oxitone.app requires macOS");
assert(
  ["arm64", "x64"].includes(arch) && Number(process.versions.node.split(".")[0]) >= 24,
  "Expected an arm64 or x64 Node 24+ distribution",
);
const version = JSON.parse(readFileSync(join(root, "packages/cli/package.json"))).version;
const out = join(root, "target", profile);
const run = (program, args) => execFileSync(program, args, { cwd: root, stdio: "inherit" });
const output = (program, args) => execFileSync(program, args, { cwd: root, encoding: "utf8" }).trim();
const vst = join(root, "packages", "vst3-host-darwin-" + arch);
const nodeLicense = join(dirname(process.execPath), "..", "LICENSE");
assert(existsSync(nodeLicense), "Use an official standalone Node distribution with its LICENSE file");

if (!process.argv.includes("--stage-only")) {
  run("pnpm", ["--filter", "@oxitone/cli...", "build"]);
  run("cargo", ["build", "--locked", "-p", "oxitone-preview", ...(profile === "debug" ? [] : ["--release"])]);
}

function icon(stage, resources) {
  const set = join(stage, "Oxitone.iconset");
  mkdirSync(set);
  for (const size of [16, 32, 128, 256, 512]) {
    for (const scale of [1, 2]) {
      const pixels = String(size * scale);
      const file = "icon_" + size + "x" + size + (scale === 2 ? "@2x" : "") + ".png";
      output("sips", ["-z", pixels, pixels, join(root, "assets/brand/oxitone-app-icon.png"), "--out", join(set, file)]);
    }
  }
  run("iconutil", ["-c", "icns", set, "-o", join(resources, "Oxitone.icns")]);
}

function demo(resources) {
  const base = mkdtempSync(join(tmpdir(), "oxitone-demo-"));
  const song = join(base, "Glass Harbor");
  const cli = join(root, "packages/cli/dist/index.js");
  try {
    output(process.execPath, [cli, "init", song]);
    cpSync(join(root, "apps/preview/demo"), join(song, "src"), { recursive: true });
    output(process.execPath, [cli, "pack", song, "-o", join(resources, "Glass Harbor.oxi")]);
  } finally {
    rmSync(base, { recursive: true, force: true });
  }
}

function notices(resources) {
  const licenses = join(resources, "LICENSES");
  for (const crateName of ["oxitone-preview", "oxitone-napi"]) {
    writeCargoLicenseNotices({ repoRoot: root, crateName, destination: join(licenses, crateName) });
  }
  cpSync(join(vst, "LICENSES"), join(licenses, "oxitone-vst3-host"), { recursive: true });
  copyFileSync(nodeLicense, join(licenses, "Node.txt"));
}

function sign(target) {
  run("codesign", ["--force", "--sign", "-", "--timestamp=none", target]);
}

function verifyRuntime(binary) {
  const archs = output("lipo", ["-archs", binary]).split(" ");
  assert(archs.includes(arch === "arm64" ? "arm64" : "x86_64"), "Wrong architecture for " + binary);
  for (const line of output("otool", ["-L", binary]).split("\n")) {
    if (binary.endsWith(".node") && line.trim().startsWith("@rpath/oxitone-native.node (")) continue;
    if (/^\s/.test(line))
      assert(/^\s+\/(System\/Library|usr\/lib)\//.test(line), "External dependency in " + binary + line);
  }
  chmodSync(binary, 0o755);
  sign(binary);
  return [...output("vtool", ["-show-build", binary]).matchAll(/minos\s+([\d.]+)/g)].map((match) => match[1]);
}

function assemble(stage, app) {
  const contents = join(app, "Contents");
  const helpers = join(contents, "Helpers");
  const resources = join(contents, "Resources");
  const cli = join(resources, "cli");
  const mac = join(contents, "MacOS");
  for (const path of [helpers, cli, mac]) mkdirSync(path, { recursive: true });
  const files = [
    [join(out, "oxitone-preview"), join(mac, "Oxitone")],
    [process.execPath, join(helpers, "node")],
    [join(vst, "bin/oxitone-vst3-host"), join(helpers, "oxitone-vst3-host")],
    [
      join(root, "packages/native-generated/oxitone-native.darwin-" + arch + ".node"),
      join(resources, "oxitone-native.node"),
    ],
  ];
  for (const [source, target] of files) copyFileSync(source, target);
  // Rust embeds the Cargo artifact path in LC_ID_DYLIB. Replace this install name
  // on the staged addon before checking every actual load command and signing.
  run("install_name_tool", ["-id", "@rpath/oxitone-native.node", join(resources, "oxitone-native.node")]);
  stageCliTree(root, cli, arch);
  assert(existsSync(join(cli, "dist/preview/desktop.js")), "Missing desktop service. Rebuild @oxitone/cli.");
  const binaries = files.map(([, path]) => path);
  for (const rel of globSync(["**/bin/esbuild", "**/*.node"], { cwd: cli })) {
    const exe = join(cli, rel);
    if (output("file", ["-b", exe]).includes("Mach-O")) binaries.push(exe);
  }
  const minimum = ["13.0", ...binaries.flatMap(verifyRuntime)]
    .sort((a, b) => a.localeCompare(b, "en", { numeric: true }))
    .at(-1);
  const plist = join(contents, "Info.plist");
  // Local debug bundles must not contend with the optimized app for Finder documents.
  const debug = profile === "debug";
  writeFileSync(
    plist,
    readFileSync(join(root, "apps/preview/Daw.plist"), "utf8")
      .replace("@IDENTIFIER@", debug ? "org.oxitone.daw.debug" : "org.oxitone.daw")
      .replace("@DISPLAY_NAME@", debug ? "Oxitone Debug" : "Oxitone")
      .replace("@HANDLER_RANK@", debug ? "Alternate" : "Owner")
      .replace("@DECLARATIONS@", debug ? "UTImportedTypeDeclarations" : "UTExportedTypeDeclarations")
      .replaceAll("@VERSION@", version)
      .replace("@MINIMUM@", minimum),
  );
  run("plutil", ["-lint", plist]);
  icon(stage, resources);
  demo(resources);
  notices(resources);
  sign(app);
  run("codesign", ["--verify", "--deep", "--strict", "--verbose=2", app]);
}

function packageApp(stage, app) {
  const name = `Oxitone-macos-${arch}.zip`;
  const archive = join(stage, name);
  const restored = join(stage, "verification");
  const copy = join(restored, "Oxitone.app");
  run("/usr/bin/ditto", ["-c", "-k", "--norsrc", "--noextattr", "--keepParent", app, archive]);
  run("/usr/bin/unzip", ["-tq", archive]);
  run("/usr/bin/ditto", ["-x", "-k", archive, restored]);
  run("codesign", ["--verify", "--deep", "--strict", copy]);
  run("/usr/bin/diff", ["-qr", app, copy]);
  return name;
}

mkdirSync(out, { recursive: true });
const stage = mkdtempSync(join(out, ".daw-"));
const app = join(stage, "Oxitone.app");
const destination = join(out, "Oxitone.app");
const backup = join(stage, "previous.app");
try {
  assemble(stage, app);
  const zip = process.argv.includes("--zip") ? packageApp(stage, app) : undefined;
  if (existsSync(destination)) renameSync(destination, backup);
  try {
    renameSync(app, destination);
    if (zip) renameSync(join(stage, zip), join(out, zip));
  } catch (error) {
    if (!existsSync(app)) renameSync(destination, app);
    if (existsSync(backup)) renameSync(backup, destination);
    throw error;
  }
  console.log("Built " + destination + " (" + arch + ", ad-hoc signed)");
  if (zip) console.log("Verified app archive " + join(out, zip));
} finally {
  // Removing the previous bundle's license tree can transiently report ENOTEMPTY on macOS.
  if (!existsSync(backup) || existsSync(destination)) rmSync(stage, { recursive: true, force: true, maxRetries: 3 });
}
