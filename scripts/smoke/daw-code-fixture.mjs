import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

/** Duplicate basenames must remain independent across editor switches and disk save. */
export async function dawCodeFixture(root) {
  const first = join(root, "drums", "beat.ts");
  const second = join(root, "synth", "parts", "beat.ts");
  await mkdir(join(root, "drums"));
  await mkdir(join(root, "synth", "parts"), { recursive: true });
  await writeFile(first, "export const beats = 4;\n");
  await writeFile(second, "export const beats = 8;\n");
  return async () => {
    if (
      (await readFile(first, "utf8")) !== "export const beats = 4;\n" ||
      (await readFile(second, "utf8")) !== "export const beats = 16;\n" ||
      (await readFile(join(root, "synth", "parts", "part-1.ts"), "utf8")) !== "export {};\n"
    )
      throw new Error("File tree saved an edit or a new module to the wrong directory");
  };
}
