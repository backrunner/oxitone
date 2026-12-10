import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const distDir = join(root, "packages", "web", "dist");

if (process.env.OXITONE_SKIP_PREPACK_WASM !== "1") {
  execFileSync("pnpm", ["--filter", "@oxitone/web", "run", "build"], { cwd: root, stdio: "inherit" });
  execFileSync(process.execPath, [join(root, "scripts", "build-wasm.mjs")], { cwd: root, stdio: "inherit" });
}

for (const file of ["index.js", "worker.js", "worklet.js", "oxitone.wasm", "oxitone-lite.wasm"]) {
  const fullPath = join(distDir, file);
  assert.ok(existsSync(fullPath), `missing @oxitone/web artifact: ${fullPath}`);
  assert.ok(statSync(fullPath).size > 0, `empty @oxitone/web artifact: ${fullPath}`);
}
