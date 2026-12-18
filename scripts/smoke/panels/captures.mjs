/** The same fixtures and isolated release executable drive every window size. */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkedSections, cleanPlayback, effects, instruments, visualizers } from "./catalog.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const panels = join(root, "target/builtin-panels");
const sizes = {
  dark: { flags: [], width: 1440, height: 920 },
  "light-narrow": { flags: ["--light", "--narrow"], width: 1440, height: 920 },
  "dark-laptop": { flags: ["--laptop"], width: 1060, height: 720 },
};

export const devices = [...instruments, ...effects, ...visualizers];

export function capture(size) {
  const { flags } = sizes[size];
  const run = (...args) =>
    execFileSync(process.execPath, ["scripts/smoke/smoke-builtin-panels.mjs", ...args, ...flags], {
      cwd: root,
      stdio: "inherit",
    });
  run("--live");
  run("--release", "--only=" + [...instruments, ...effects].join(","));
}

export function verifiedImage(id, size) {
  const { width, height } = sizes[size];
  const live = visualizers.includes(id);
  const image = join(panels, (live ? "live-" : "release-") + size, id + ".png");
  const log = readFileSync(image + ".log", "utf8");
  if (!log.includes("Preview capture saved")) throw new Error("Incomplete capture: " + image);
  const expected = Number(log.match(/^Compact sections verified · (\d+) groups/m)?.[1] ?? 1);
  const measurements = log.match(/^Control text measured · [1-9]\d* controls · \d+ choices$/gm);
  if (measurements?.length !== expected || log.includes("Control text overflow"))
    throw new Error("Missing measurement or truncated value or caption: " + image);
  if (!/^Panel scroll range 0 pt$/m.test(log))
    throw new Error("The default panel must fit without scrolling: " + image);
  if (size !== "dark" && !checkedSections(id, log, size === "dark-laptop"))
    throw new Error("Missing section or unexpected scroll in compact controls: " + image);
  if (live && !cleanPlayback(log)) throw new Error("Playback check failed: " + image);
  const header = readFileSync(image).subarray(0, 24);
  if (
    header.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a" ||
    header.readUInt32BE(16) < width ||
    header.readUInt32BE(20) < height
  )
    throw new Error("Missing full native window: " + image);
  return image;
}
