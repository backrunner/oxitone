import { build } from "esbuild";
import { copyFile, mkdir, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const shared = {
  absWorkingDir: fileURLToPath(new URL("../../../", import.meta.url)),
  bundle: true,
  format: "esm",
  platform: "browser",
  target: "es2022",
  outdir: "examples/web/dist",
  minify: true,
  sourcemap: true,
};

export const appOptions = {
  ...shared,
  entryPoints: {
    main: "examples/web/src/main.ts",
    song: process.env.OXITONE_WEB_SONG_ENTRY ?? "examples/web/src/song.ts",
  },
  splitting: true,
};

export const runtimeOptions = {
  ...shared,
  entryPoints: {
    worker: "packages/web/src/worker.ts",
    worklet: "packages/web/src/worklet.ts",
  },
  splitting: false,
};

export async function bundle() {
  const dist = new URL("../dist/", import.meta.url);
  await rm(dist, { recursive: true, force: true });
  await mkdir(dist, { recursive: true });
  await Promise.all([build(appOptions), build(runtimeOptions)]);
  await copyFile(new URL("../index.html", import.meta.url), new URL("../dist/index.html", import.meta.url));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await bundle();
