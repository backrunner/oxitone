import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// pnpm normalizes file modes while packing. Test the exact payload that
// will reach npm, without fixing permissions or falling back to a dev build.
export function verifyPreviewArchive(archive) {
  const directory = mkdtempSync(join(tmpdir(), "oxitone-preview-pack-"));
  try {
    execFileSync("tar", ["-xzf", archive, "-C", directory]);
    const app = join(directory, "package", "Oxitone Preview.app");
    const executable = join(app, "Contents", "MacOS", "oxitone-preview");
    execFileSync("codesign", ["--verify", "--strict", "--deep", app]);
    const help = execFileSync(executable, ["--help"], { encoding: "utf8", timeout: 15_000 });
    assert.match(help, /oxitone-preview --socket/);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
