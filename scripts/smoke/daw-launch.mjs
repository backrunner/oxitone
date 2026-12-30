/** Exercise the OS launch path without screen capture permissions or a system audio device. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function launchArguments(app, log, mode, args) {
  const background = process.env.OXITONE_PREVIEW_CAPTURE_BACKGROUND === "1";
  const env = {
    OXITONE_PREVIEW_SIMULATED: "1",
    ...(background ? { OXITONE_PREVIEW_CAPTURE_BACKGROUND: "1" } : {}),
    OXITONE_PREVIEW_CAPTURE: log,
    OXITONE_PREVIEW_CAPTURE_DESKTOP: mode,
    OXITONE_PREVIEW_APPEARANCE: "dark",
  };
  return [
    ...(background ? ["-g"] : []),
    "-n",
    "-W",
    "-a",
    app,
    "--stderr",
    log,
    ...Object.entries(env).flatMap(([key, value]) => ["--env", key + "=" + value]),
    ...args,
  ];
}

function launch(app, log, mode, args) {
  writeFileSync(log, "");
  execFileSync("/usr/bin/open", launchArguments(app, log, mode, args), { timeout: 90_000 });
  return readFileSync(log, "utf8").normalize();
}

/** Run from the build volume as well as a relocated bundle. A ready document requires the matching native graph. */
export function exerciseLaunchServices({ source, app, work, demo }) {
  const original = readFileSync(demo);
  const confirmation = launch(app, join(work, "finder.log"), "finder", [demo]);
  assert(confirmation.includes("Finder confirmation presented for " + demo.normalize()), confirmation);
  assert(!confirmation.includes("Oxitone document bridge"), confirmation);
  assert.deepEqual(readFileSync(demo), original);
  for (const [binary, action, name] of [
    [source, "--demo", "Demo copy.oxi"],
    [source, "--create", "新歌.oxi"],
    [app, "--create", "Folder project"],
  ]) {
    const destination = join(work, name);
    const log = launch(binary, destination + ".log", "launched", ["--args", action, destination]);
    assert(log.includes("Oxitone document bridge"), log);
    assert(log.includes("Desktop launched verified"), log);
    if (action === "--demo") assert.deepEqual(readFileSync(destination), original);
    else if (name.endsWith(".oxi")) assert(statSync(destination).size > 0);
    else assert(statSync(join(destination, "src/song.ts")).isFile());
  }
  console.log("Verified Launch Services for existing .oxi confirmation, demo, new .oxi and TypeScript folder");
}
