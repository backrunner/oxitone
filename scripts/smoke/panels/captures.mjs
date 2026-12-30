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
  light: { flags: ["--light"], width: 1440, height: 920 },
  "dark-narrow": { flags: ["--narrow"], width: 1440, height: 920 },
  "light-narrow": { flags: ["--light", "--narrow"], width: 1440, height: 920 },
  "dark-laptop": { flags: ["--laptop"], width: 1060, height: 720 },
};

export const devices = [...instruments, ...effects, ...visualizers];

// Read the final native bounds in points, independently of Retina scale.
export function panelFrame(log, size, image) {
  const frame = log.match(/^Panel frame · ([\d.]+) ([\d.]+) ([\d.]+) ([\d.]+) pt$/m);
  if (!frame) throw new Error("Missing native panel frame: " + image);
  const [x, y, w, h] = frame.slice(1).map(Number);
  const { width, height, flags } = sizes[size];
  if (!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width && y + h <= height))
    throw new Error("Panel outside native window: " + image);
  if (flags.includes("--narrow") && (w !== 440 || h !== 540)) throw new Error("Unexpected compact frame: " + image);
  return [x, y, x + w, y + h];
}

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

export function verifiedImage(id, size, page) {
  const { width, height, flags } = sizes[size];
  const compact = flags.includes("--narrow") || flags.includes("--laptop");
  const live = visualizers.includes(id);
  const image = join(panels, (live ? "live-" : "release-") + size + (page ? "-" + page : ""), id + ".png");
  const log = readFileSync(image + ".log", "utf8");
  if (!log.includes("Preview capture saved")) throw new Error("Incomplete capture: " + image);
  panelFrame(log, size, image);
  const expected = Number(log.match(/^Compact sections verified · (\d+) groups/m)?.[1] ?? 1);
  const measurements = log.match(/^Control text measured · [1-9]\d* controls · \d+ choices$/gm);
  if (measurements?.length !== expected || log.includes("Control text overflow"))
    throw new Error("Missing measurement or truncated value or caption: " + image);
  if (!/^Panel scroll range 0 pt$/m.test(log))
    throw new Error("The default panel must fit without scrolling: " + image);
  if (compact && !checkedSections(id, log, flags.includes("--laptop"), page))
    throw new Error("Missing section or unexpected scroll in compact controls: " + image);
  if (page && !compact && expected !== 1) throw new Error("Unexpected page collapse: " + image);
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
