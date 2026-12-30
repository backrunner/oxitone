import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it, vi } from "vitest";
import { watchProjectDocument } from "../../src/source/document/document-watch.js";

// Model the macOS handover where the watcher never delivers the queued song.ts event.
vi.mock("node:fs", async (original) => ({
  ...(await original<typeof import("node:fs")>()),
  watch: () => ({ on: vi.fn(), close: vi.fn() }),
}));

it("rechecks a parent edit missed during a change in directory subscriptions, once", async () => {
  const root = await mkdtemp(join(tmpdir(), "oxitone-watch-handover-"));
  const entry = join(root, "song.ts");
  const parts = join(root, "parts");
  let refresh: () => void = () => {};
  const document = {
    view: { status: "ready" },
    dependencyPaths: [entry],
    sourceDirectories: new Map([[root, new Set(["song.ts"])]]),
    subscribe: (listener: () => void) => {
      refresh = listener;
      refresh();
      return () => {};
    },
    synchronizeDisk: vi.fn(async () => {}),
  };
  const errors: unknown[] = [];
  let stop: (() => void) | undefined;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    await writeFile(entry, "export {};\n");
    stop = watchProjectDocument(document, entry, (error) => errors.push(error));
    await vi.advanceTimersByTimeAsync(500);
    expect(document.synchronizeDisk).not.toHaveBeenCalled();
    await mkdir(parts);
    document.sourceDirectories = new Map([
      [root, new Set(["song.ts", "parts"])],
      [parts, new Set<string>()],
    ]);
    await writeFile(entry, 'import "./parts/voice.mjs";\n');
    refresh();
    await vi.advanceTimersByTimeAsync(500);
    expect(document.synchronizeDisk).toHaveBeenCalledTimes(1);
    refresh();
    await vi.advanceTimersByTimeAsync(1000);
    expect(document.synchronizeDisk).toHaveBeenCalledTimes(1);
    expect(errors).toEqual([]);
  } finally {
    stop?.();
    vi.useRealTimers();
    await rm(root, { force: true, recursive: true });
  }
});
