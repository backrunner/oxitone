import { execFileSync } from "node:child_process";
import { expect, it } from "vitest";
import * as source from "../../src/index.js";

it("keeps the full protocol in a single runtime entry and schema generation separate", () => {
  // Use a disposable process to see the real package resolver and its cold module graph.
  const probe = `
    import assert from "node:assert/strict";
    import { registerHooks } from "node:module";
    import { resolve } from "node:path";
    const entry = import.meta.resolve("@oxitone/protocol");
    const root = new URL(".", entry).href;
    const files = new Set();
    const hooks = registerHooks({
      load(url, context, next) {
        if (url.startsWith(root)) files.add(url);
        return next(url, context);
      },
    });
    const api = await import("@oxitone/protocol");
    hooks.deregister();
    assert.deepEqual([...files], [entry]);
    const { repoRoot } = await import("./dist/gen/output.js");
    assert.equal(repoRoot, resolve("../.."));
    assert.equal(api.renderOptionsSchema.parse({path: "mix.wav", ifExists: "number"}).ifExists, "number");
    console.log(JSON.stringify(Object.keys(api).sort()));
  `;
  const names = execFileSync(process.execPath, ["--input-type=module", "--eval", probe], {
    cwd: new URL("../../", import.meta.url),
    encoding: "utf8",
  });
  expect(JSON.parse(names)).toEqual(Object.keys(source).sort());
});
