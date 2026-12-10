import { readFileSync } from "node:fs";
import { writeWorkerResult } from "../../worker-result.js";
import { createEngine, dispose, getPluginInfo, registerOxp, registerPlugin } from "@oxitone/native";
import {
  engineOptionsSchema,
  registerOxpOptionsSchema,
  registerPluginOptionsSchema,
  OxitoneError,
  ErrorCode,
} from "@oxitone/protocol";

/** Validate only the selected library or `.oxp` package in a disposable helper. No DSP instances or device are created. */
try {
  const input = JSON.parse(readFileSync(process.argv[2]!, "utf8"));
  const engine = createEngine(
    engineOptionsSchema.parse({
      allowPlugins: input.allowPlugins ?? "signed-only",
      ...(input.loadBuiltins === undefined ? {} : { loadBuiltins: input.loadBuiltins }),
    }),
  );
  try {
    if (input.oxpRegistration) {
      const registration = registerOxpOptionsSchema.parse(input.oxpRegistration);
      const registered = registerOxp(engine, registration);
      writeWorkerResult(
        JSON.stringify({
          registered,
          info: getPluginInfo(engine, registered.pluginId, registered.pluginVersion),
        }),
      );
    } else {
      const registration = registerPluginOptionsSchema.parse(input.registration);
      const registered = registerPlugin(engine, registration);
      writeWorkerResult(
        JSON.stringify({
          registered,
          info: getPluginInfo(engine, registered.pluginId, registered.pluginVersion),
        }),
      );
    }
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
