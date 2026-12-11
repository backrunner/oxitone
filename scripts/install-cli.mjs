import { access, chmod, lstat, mkdir, readlink, symlink, unlink } from "node:fs/promises";
import { constants } from "node:fs";
import { homedir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const forceJs = args.includes("--js");
const dirArg = args.find((arg) => !arg.startsWith("-"));

const jsEntry = fileURLToPath(new URL("../packages/cli/dist/index.js", import.meta.url));
const rustCandidates = [
  fileURLToPath(new URL("../target/release/oxitone", import.meta.url)),
  fileURLToPath(new URL("../target/debug/oxitone", import.meta.url)),
];

let entry = jsEntry;
let mode = "js";
if (!forceJs) {
  for (const candidate of rustCandidates) {
    try {
      await access(candidate, constants.X_OK);
      entry = candidate;
      mode = "rust";
      break;
    } catch {
      /* Try next built binary. */
    }
  }
}

await access(entry, constants.R_OK);
await chmod(entry, 0o755);

const directory = resolve(dirArg ?? join(homedir(), ".local", "bin"));
const executable = join(directory, "oxitone");
await mkdir(directory, { recursive: true });

const allowedTargets = new Set([jsEntry, ...rustCandidates]);
try {
  const info = await lstat(executable);
  if (!info.isSymbolicLink()) {
    throw new Error(`Existing ${executable} belongs to another installation; choose another bin directory`);
  }
  const existingTarget = resolve(dirname(executable), await readlink(executable));
  if (existingTarget !== entry) {
    if (!allowedTargets.has(existingTarget)) {
      throw new Error(`Existing ${executable} belongs to another installation; choose another bin directory`);
    }
    await unlink(executable);
    await symlink(entry, executable);
  }
} catch (error) {
  if (error.code !== "ENOENT") throw error;
  await symlink(entry, executable);
}

console.log(`Installed ${executable} -> ${entry} (${mode} CLI)`);
const viewers = [
  fileURLToPath(new URL("../target/release/Oxitone Preview.app/Contents/MacOS/oxitone-preview", import.meta.url)),
  fileURLToPath(new URL("../target/release/oxitone-preview", import.meta.url)),
  fileURLToPath(new URL("../target/debug/Oxitone Preview.app/Contents/MacOS/oxitone-preview", import.meta.url)),
  fileURLToPath(new URL("../target/debug/oxitone-preview", import.meta.url)),
];
let viewer;
for (const candidate of viewers) {
  try {
    await access(candidate, constants.X_OK);
    viewer = candidate;
    break;
  } catch {
    /* Try next built viewer. */
  }
}
if (viewer) {
  console.log(`DAW viewer ready: ${viewer}`);
} else {
  console.log("DAW viewer not built yet; run `pnpm build:preview` to enable `oxitone daw` and `oxitone preview`.");
}
if (!(process.env.PATH ?? "").split(delimiter).includes(directory)) {
  console.log(`Add this directory to your shell PATH: ${directory}`);
} else console.log("Ready: oxitone --help");
