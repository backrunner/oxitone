import { libConfig } from "../../scripts/vite-lib.ts";

// A fresh evaluator loads the schemas for every edit. Keep the generator out
// of that import and preserve the nested import.meta.url used to locate schemas.
export default libConfig({
  packageDir: import.meta.dirname,
  bundleEntries: ["index", "generate", "gen/output"],
});
