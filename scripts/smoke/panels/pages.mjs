/** Native subpage navigation at each supported review size. */
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { instrumentPages } from "./catalog.mjs";
import { verifiedImage } from "./captures.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const fromCaptures = process.argv.includes("--from-captures");
const sizes = [
  ["dark", []],
  ["light-narrow", ["--light", "--narrow"]],
  ["dark-laptop", ["--laptop"]],
];

let count = 0;
for (const [size, flags] of sizes) {
  for (const [id, pages] of Object.entries(instrumentPages)) {
    for (const page of Object.keys(pages).slice(1)) {
      if (!fromCaptures) {
        execFileSync(
          process.execPath,
          ["scripts/smoke/smoke-builtin-panels.mjs", "--release", "--only=" + id, "--page=" + page, ...flags],
          { cwd: root, stdio: "inherit" },
        );
      }
      verifiedImage(id, size, page);
      count++;
    }
  }
}
console.log(`${count} native instrument pages · checked controls, sections and scroll range`);
