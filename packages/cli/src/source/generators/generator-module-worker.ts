import { readFileSync, realpathSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { enableProjectTypeScript, runtime } from "../../runtime.js";
import { writeWorkerResult } from "../../worker-result.js";

async function loadGenerator(entry: string) {
  if (runtime === "deno" && /\.[cm]?tsx?$/.test(entry)) {
    const { build } = await import("esbuild");
    const { bundleCode, projectBuildOptions } = await import("../../bundle.js");
    const code = bundleCode(await build(projectBuildOptions(entry)), entry);
    return import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
  }
  await enableProjectTypeScript();
  return import(pathToFileURL(entry).href);
}

try {
  const payloadPath = realpathSync(resolve(process.argv[2]!));
  const payload = JSON.parse(readFileSync(payloadPath, "utf8")) as {
    entryPath: string;
    input: unknown;
    stagingDir: string;
  };
  const loaded = await loadGenerator(realpathSync(resolve(payload.entryPath)));
  const plugin = loaded.default ?? loaded.plugin ?? loaded;
  if (!plugin || typeof plugin.executeAction !== "function") {
    throw new OxitoneError(ErrorCode.PluginAbiMismatch, "Generator module must export executeAction");
  }
  const output = await plugin.executeAction(payload.input, {
    signal: new AbortController().signal,
    stagingDir: payload.stagingDir,
  });
  const encoded = JSON.stringify({ ok: true, output });
  if (Buffer.byteLength(encoded) > 64 * 1024 * 1024) {
    throw new OxitoneError(ErrorCode.BudgetExceeded, "Generator module output exceeds 64 MiB");
  }
  writeWorkerResult(encoded);
} catch (error) {
  const code = OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.PluginHostCrashed;
  const message = error instanceof Error ? error.message : String(error);
  try {
    writeWorkerResult(JSON.stringify({ ok: false, error: { code, message } }));
  } catch {
    /* The parent also checks the exit code when the result channel is unavailable. */
  }
  process.exitCode = 1;
}
