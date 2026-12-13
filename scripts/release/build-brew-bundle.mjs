#!/usr/bin/env node
// Build and smoke-test a self-contained macOS tarball for Homebrew (`oxitone-v<ver>-darwin-<arch>.tar.gz`).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { signMacPath } from "./sign-macos.mjs";
import { stageCliTree } from "./stage-cli-tree.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const arch = process.argv[2] && !process.argv[2].startsWith("--") ? process.argv[2] : process.arch;
assert.ok(["arm64", "x64"].includes(arch), "expected arm64 or x64");
assert.equal(process.platform, "darwin", "Homebrew bundle must be built on macOS");
assert.equal(process.arch, arch, `build darwin-${arch} bundle on its matching macOS runner`);

function flagValue(flag, fallback) {
  const index = process.argv.indexOf(flag);
  return index !== -1 && process.argv[index + 1] ? process.argv[index + 1] : fallback;
}

const pkgVersion = JSON.parse(readFileSync(join(root, "packages", "cli", "package.json"), "utf8")).version;
const version = flagValue("--version", pkgVersion);
const outDir = resolve(flagValue("--out", join(root, "target", "release-dist")));
const skipSmoke = process.argv.includes("--skip-smoke");

const nativeBinary = join(root, "packages", `native-darwin-${arch}`, `oxitone-native.darwin-${arch}.node`);
const vst3Host = join(root, "packages", `vst3-host-darwin-${arch}`, "bin", "oxitone-vst3-host");
const previewApp = join(root, "packages", `preview-darwin-${arch}`, "Oxitone Preview.app");
const rustCliBinary = join(root, "target", "release", "oxitone");

if (!existsSync(rustCliBinary)) {
  execFileSync("cargo", ["build", "-p", "oxitone-cli", "--release"], { cwd: root, stdio: "inherit" });
}

for (const [label, path] of [
  ["native Rust CLI", rustCliBinary],
  ["native addon", nativeBinary],
  ["VST3 host", vst3Host],
  ["Preview app", previewApp],
]) {
  assert.ok(existsSync(path), `missing built ${label} at ${path}; run platform package build first`);
}

const stageRoot = mkdtempSync(join(tmpdir(), `oxitone-brew-stage-${arch}-`));
const bundleDir = join(stageRoot, "bundle");
const cliDir = join(bundleDir, "cli");

try {
  mkdirSync(join(bundleDir, "bin"), { recursive: true });
  mkdirSync(join(bundleDir, "native"), { recursive: true });
  mkdirSync(join(bundleDir, "vst3"), { recursive: true });
  mkdirSync(join(bundleDir, "LICENSES"), { recursive: true });

  stageCliTree(root, cliDir, arch);

  const stagedRustCli = join(bundleDir, "bin", "oxitone");
  copyFileSync(rustCliBinary, stagedRustCli);
  chmodSync(stagedRustCli, 0o755);
  signMacPath(stagedRustCli);

  writeFileSync(
    join(bundleDir, "install-receipt.json"),
    `${JSON.stringify({ formatVersion: 1, channel: "standalone", version, arch }, null, 2)}\n`,
  );

  copyFileSync(nativeBinary, join(bundleDir, "native", `oxitone-native.darwin-${arch}.node`));
  chmodSync(join(bundleDir, "native", `oxitone-native.darwin-${arch}.node`), 0o755);
  copyFileSync(vst3Host, join(bundleDir, "vst3", "oxitone-vst3-host"));
  chmodSync(join(bundleDir, "vst3", "oxitone-vst3-host"), 0o755);
  cpSync(previewApp, join(bundleDir, "Oxitone Preview.app"), { recursive: true });
  chmodSync(join(bundleDir, "Oxitone Preview.app", "Contents", "MacOS", "oxitone-preview"), 0o755);
  copyFileSync(join(root, "LICENSE"), join(bundleDir, "LICENSE"));
  for (const layer of [`native-darwin-${arch}`, `vst3-host-darwin-${arch}`, `preview-darwin-${arch}`]) {
    const srcLicenses = join(root, "packages", layer, "LICENSES");
    if (existsSync(srcLicenses)) cpSync(srcLicenses, join(bundleDir, "LICENSES", layer), { recursive: true });
  }

  mkdirSync(outDir, { recursive: true });
  const archiveName = `oxitone-v${version}-darwin-${arch}.tar.gz`;
  const archivePath = join(outDir, archiveName);
  execFileSync("tar", ["-czf", archivePath, "-C", bundleDir, "."], { stdio: "inherit" });

  const sha256 = createHash("sha256").update(readFileSync(archivePath)).digest("hex");
  writeFileSync(`${archivePath}.sha256`, `${sha256}  ${archiveName}\n`);
  console.log(`Built ${archivePath} (${sha256})`);

  if (!skipSmoke) {
    smokeExtractedArchive(archivePath, version, arch);
  }
} finally {
  rmSync(stageRoot, { recursive: true, force: true });
}

function smokeExtractedArchive(archivePath, expectedVersion, targetArch) {
  const verifyRoot = mkdtempSync(join(tmpdir(), "oxitone-brew-smoke-"));
  const libexec = join(verifyRoot, "libexec");
  const projectDir = join(verifyRoot, "song-project");
  try {
    mkdirSync(libexec, { recursive: true });
    mkdirSync(projectDir, { recursive: true });
    execFileSync("tar", ["-xzf", archivePath, "-C", libexec], { stdio: "inherit" });

    const env = {
      ...process.env,
      OXITONE_NO_UPDATE_CHECK: "1",
      OXITONE_JS_RUNTIME: process.execPath,
      OXITONE_NATIVE_PATH: join(libexec, "native", `oxitone-native.darwin-${targetArch}.node`),
      OXITONE_VST3_HOST_PATH: join(libexec, "vst3", "oxitone-vst3-host"),
      OXITONE_PREVIEW_PATH: join(libexec, "Oxitone Preview.app"),
    };
    const rustEntry = join(libexec, "bin", "oxitone");
    const cliEntry = join(libexec, "cli", "dist", "index.js");

    const rustVerOut = execFileSync(rustEntry, ["--version"], {
      cwd: projectDir,
      env,
      encoding: "utf8",
    }).trim();
    assert.equal(rustVerOut, `oxitone ${expectedVersion}`);

    const verOut = execFileSync(process.execPath, [cliEntry, "--version"], {
      cwd: projectDir,
      env,
      encoding: "utf8",
    }).trim();
    assert.equal(verOut, `oxitone ${expectedVersion}`);

    const run = (...args) => execFileSync(rustEntry, args, { cwd: projectDir, env, encoding: "utf8" });
    assert.equal(
      run("--help"),
      execFileSync(process.execPath, [cliEntry, "--help"], { cwd: projectDir, env, encoding: "utf8" }),
    );
    run("init", ".");
    assert.ok(JSON.parse(run("project", "check", ".", "--json")).ok);
    const songPath = join(projectDir, "src", "song.ts");
    const audio = JSON.parse(run("render", songPath, "starter.wav"));
    assert.ok(audio.files[0].peakDbfs > -50);
    assert.equal(JSON.parse(run("export-midi", songPath, "starter.mid")).diagnostics.noteTrackCount, 1);
    const builtPath = join(projectDir, "song.mjs");
    execFileSync(rustEntry, ["build", songPath, "-o", builtPath], {
      cwd: projectDir,
      env,
      stdio: "inherit",
    });
    assert.ok(existsSync(builtPath), "oxitone build (delegated from native Rust CLI) should emit standalone bundle");

    const snapshotPath = join(projectDir, "snapshot.json");
    execFileSync(
      process.execPath,
      [
        "--input-type=module",
        "-e",
        `import { writeFileSync } from "node:fs"; import { pathToFileURL } from "node:url"; const mod = await import(pathToFileURL(process.argv[1]).href); writeFileSync(process.argv[2], JSON.stringify(mod.default.snapshot()));`,
        builtPath,
        snapshotPath,
      ],
      { cwd: projectDir, env, stdio: "inherit" },
    );

    const wavPath = join(projectDir, "out.wav");
    execFileSync(process.execPath, [cliEntry, "render", snapshotPath, wavPath], {
      cwd: projectDir,
      env,
      stdio: "inherit",
    });
    assert.equal(
      readFileSync(wavPath).subarray(0, 4).toString("ascii"),
      "RIFF",
      "oxitone render must output valid WAV",
    );

    const midiPath = join(projectDir, "out.mid");
    execFileSync(process.execPath, [cliEntry, "export-midi", snapshotPath, midiPath], {
      cwd: projectDir,
      env,
      stdio: "inherit",
    });
    assert.equal(
      readFileSync(midiPath).subarray(0, 4).toString("ascii"),
      "MThd",
      "oxitone export-midi must output valid MIDI",
    );

    const doctor = JSON.parse(execFileSync(rustEntry, ["doctor"], { cwd: projectDir, env, encoding: "utf8" }));
    assert.ok(typeof doctor.protocolVersion === "string" && doctor.protocolVersion.length > 0);
    assert.equal(doctor.channel, "standalone");
    assert.equal(doctor.components?.tsDocumentService?.available, true);
    console.log(
      "Verified extracted release bundle outside repo (native + delegated CLI, build, render, export-midi, doctor).",
    );
  } finally {
    rmSync(verifyRoot, { recursive: true, force: true });
  }
}
