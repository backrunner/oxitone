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

    const standalone = join(dir, "Relocated DAW.app");
    const daw = join(standalone, "Contents", "MacOS", "Oxitone");
    await mkdir(join(standalone, "Contents", "MacOS"), { recursive: true });
    await writeFile(daw, "#!/bin/sh\n", { mode: 0o644 });
    await expect(resolveViewerPath(standalone)).rejects.toThrow();
    await chmod(daw, 0o755);
    expect(await resolveViewerPath(standalone)).toBe(standalone);

    const previous = process.env.OXITONE_PREVIEW_PATH;
    try {
      process.env.OXITONE_PREVIEW_PATH = bundle;
      expect(await resolveViewerPath()).toBe(bundle);

      process.env.OXITONE_PREVIEW_PATH = join(dir, "missing.app");
      await expect(resolveViewerPath()).rejects.toThrow();

      process.env.OXITONE_PREVIEW_PATH = "";
      await expect(resolveViewerPath()).rejects.toThrow("OXITONE_PREVIEW_PATH");
    } finally {
      if (previous === undefined) delete process.env.OXITONE_PREVIEW_PATH;
      else process.env.OXITONE_PREVIEW_PATH = previous;
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
