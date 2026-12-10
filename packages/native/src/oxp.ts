import {
  registerOxpOptionsSchema,
  registeredOxpSchema,
  type RegisterOxpOptions,
  type RegisteredOxp,
} from "@oxitone/protocol";
import { call } from "./call.js";
import type { EngineHandle } from "./index.js";
import { parseRequest } from "./request.js";

/** Verify, materialize, and register a standalone `.oxp` package (solid OXP1 or bundle). */
export function registerOxp(engine: EngineHandle, options: RegisterOxpOptions): RegisteredOxp {
  const validated = parseRequest(registerOxpOptionsSchema, options, "oxp.registration");
  const result = call((binding) => binding.registerOxp(engine.id, JSON.stringify(validated)));
  return registeredOxpSchema.parse(JSON.parse(result));
}

/** Verify and inspect an `.oxp` package through the native Rust verifier without calling `dlopen`. */
export function inspectOxpNative(path: string): Record<string, unknown> {
  const result = call((binding) => binding.inspectOxp(path));
  return JSON.parse(result) as Record<string, unknown>;
}
