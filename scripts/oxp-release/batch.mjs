import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { packOxpNpm, publishOxpNpm } from "../../packages/oxp/dist/index.js";

export async function prepareBatch(directory, plan, signed) {
  const outputDirectory = join(directory, "npm");
  await mkdir(outputDirectory);
  const packed = [];
  for (const { id, spec } of plan) {
    const pkg = await packOxpNpm(join(directory, id + ".oxp"), {
      outputDirectory,
      repository: "backrunner/oxitone",
      licensePath: "LICENSE",
    });
    if (pkg.receipt.spec !== spec) throw new Error("Plan does not match compiled OXP " + id);
    await publishOxpNpm(pkg, "dry-run");
    packed.push(pkg);
  }
  const receipts = { formatVersion: 1, signed, releases: packed.map((p) => p.receipt) };
  await writeFile(join(directory, "receipts.json"), JSON.stringify(receipts, null, 2) + "\n", { flag: "wx" });
  return packed;
}
