import { compile, createEngine, dispose, registerOxp, registerPlugin, registerVst3 } from "@oxitone/native";
import { engineOptionsSchema, type PreviewSnapshotFrame } from "@oxitone/protocol";
import { sourceSpan } from "../eval/source-timing.js";

/** Control-side graph preparation only. Never starts a session or opens a system audio output. */
export function validateProjectFrame(frame: PreviewSnapshotFrame): void {
  const done = sourceSpan("native-validation");
  try {
    withProjectEngine(frame, (engine) => compile(engine, frame.snapshot, { assetBaseDir: frame.assetBaseDir }));
  } finally {
    done();
  }
}

/** Use the project's complete plugin set for a synchronous offline operation. */
export function withProjectEngine<T>(
  frame: PreviewSnapshotFrame,
  run: (engine: ReturnType<typeof createEngine>) => T,
): T {
  const engine = createEngine(
    engineOptionsSchema.parse({
      sampleRate: frame.snapshot.sampleRate,
      blockSize: frame.snapshot.blockSize,
      allowPlugins: frame.allowPlugins,
      ...(frame.loadBuiltins === undefined ? {} : { loadBuiltins: frame.loadBuiltins }),
    }),
  );
  try {
    for (const plugin of frame.plugins) registerPlugin(engine, plugin);
    for (const oxp of frame.oxpPlugins ?? []) registerOxp(engine, oxp);
    for (const plugin of frame.vst3Plugins) registerVst3(engine, plugin);
    return run(engine);
  } finally {
    dispose(engine);
  }
}
