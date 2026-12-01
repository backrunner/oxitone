import { readFileSync } from "node:fs";
import { writeWorkerResult } from "../../worker-result.js";
import { createEngine, dispose, getPluginInfo, registerPlugin } from "@oxitone/native";
import { engineOptionsSchema, registerPluginOptionsSchema, OxitoneError, ErrorCode } from "@oxitone/protocol";

/** Validate only the selected library in a disposable helper. No DSP instances or device are created. */
try {
  const input = JSON.parse(readFileSync(process.argv[2]!, "utf8"));
  const registration = registerPluginOptionsSchema.parse(input.registration);
  const engine = createEngine(engineOptionsSchema.parse({ allowPlugins: input.allowPlugins ?? "signed-only" }));
  try {
    const registered = registerPlugin(engine, registration);
    writeWorkerResult(
      JSON.stringify({ registered, info: getPluginInfo(engine, registered.pluginId, registered.pluginVersion) }),
    );
  } finally {
    dispose(engine);
  }
} catch (error) {
  writeWorkerResult(
    JSON.stringify({
      error: {
        code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.PluginManifestMismatch,
        message: String(error),
      },
    }),
  );
}
