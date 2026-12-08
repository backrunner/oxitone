import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it } from "vitest";
import { beatFromWire } from "@oxitone/protocol";
import { ProjectDocument } from "../../src/source/index.js";

const cleanup: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  for (const action of cleanup.splice(0).reverse()) await action();
});

async function open(source: string): Promise<{ entry: string; document: ProjectDocument }> {
  const root = await mkdtemp(join(tmpdir(), "oxitone-arrangement-writer-"));
  cleanup.push(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../../core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  const entry = join(root, "song.ts");
  await writeFile(entry, source);
  const document = await ProjectDocument.open({ entry });
  cleanup.push(async () => document.close());
  expect(document.view.status, document.view.diagnostic?.message).toBe("ready");
  return { entry, document };
}

it("matches new placements by builder order when generated IDs do not sort in creation order", async () => {
  const { entry, document } = await open(
    "import { Project, chord } from '@oxitone/core'; const p = new Project(); const ch = p.addChannel(); p.addTrack('Lane').use(ch).pattern(chord(60, 'major')).at({bar:1}); export default p;\n",
  );
  // A long brush stroke: the restored builder's base36 serials cross from one to two digits.
  const starts = Array.from({ length: 40 }, (_, i) => 4 + i * 4);
  await document.arrange(0, {
    action: "batch",
    edits: starts.map((startBeat) => ({
      action: "duplicate" as const,
      kind: "pattern" as const,
      resource: 0,
      clip: 0,
      track: 0,
      startBeat,
    })),
  });
  const snapshot = document.frame!.snapshot;
  expect(snapshot.patternClips.map((clip) => beatFromWire(clip.startBeat)).sort((a, b) => a - b)).toEqual([
    0,
    ...starts,
  ]);
  // Track membership keeps the authored placement order.
  const order = document.view.arrangementOrder!.patternClips;
  expect(order.map((id) => beatFromWire(snapshot.patternClips.find((clip) => clip.id === id)!.startBeat))).toEqual([
    0,
    ...starts,
  ]);
  expect(document.view.files.find((file) => file.path === entry)!.text.match(/\.arrange\(/g)).toHaveLength(1);
  await document.undo(document.view.revision);
  expect(document.frame!.snapshot.patternClips).toHaveLength(1);
});
