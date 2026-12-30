import { libConfig } from "../../scripts/vite-lib.ts";

// Every edit evaluates the song in a fresh process. Bundle implementation
// modules once, keeping all package.json conditional imports independently resolvable.
export default libConfig({
  packageDir: import.meta.dirname,
  bundleEntries: [
    "index",
    "platform-path",
    "project/files",
    "presets/files",
    "browser/path",
    "browser/project-files",
    "browser/preset-files",
  ],
});
