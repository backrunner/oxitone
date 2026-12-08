import { chmod, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { resolveViewerPath } from "../../src/preview/launch.js";

it("validates the bundle executable inside .app viewers", async () => {
  const dir = await mkdtemp(join(tmpdir(), "oxitone-viewer-"));
  try {
    const bundle = join(dir, "Oxitone Preview.app");
    await mkdir(join(bundle, "Contents", "MacOS"), { recursive: true });
    await expect(resolveViewerPath(bundle)).rejects.toThrow();

    const executable = join(bundle, "Contents", "MacOS", "oxitone-preview");
    await writeFile(executable, "#!/bin/sh\n");
    await chmod(executable, 0o644);
    await expect(resolveViewerPath(bundle)).rejects.toThrow();

    await chmod(executable, 0o755);
    expect(await resolveViewerPath(bundle)).toBe(bundle);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
