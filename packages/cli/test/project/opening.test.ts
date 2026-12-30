import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { createProject } from "../../src/project-cmd/init.js";
import { ProjectDocument } from "../../src/source/index.js";
import { until } from "../helpers/preview-helpers.js";

it("cancels only the pending document, including its active source worker", async () => {
  const root = await mkdtemp(join(tmpdir(), "oxitone-opening-"));
  const entry = join(root, "waiting.ts");
  const marker = join(root, "started");
  const ready = join(root, "Ready.oxi");
  const starting = new AbortController();
  const live = new AbortController();
  let document: ProjectDocument | undefined;
  try {
    await createProject(ready);
    document = await ProjectDocument.open({ entry: ready }, live.signal);
    live.abort();
    expect(document.view.status).toBe("ready");

    const source = `import { writeFileSync } from "node:fs";
export default async function pending() {
  writeFileSync(${JSON.stringify(marker)}, "started");
  await new Promise(resolve => setTimeout(resolve, 8000));
}`;
    await writeFile(entry, source);
    const pending = ProjectDocument.open({ entry }, starting.signal);
    await until(() => existsSync(marker), 10_000);
    starting.abort();
    await expect(pending).rejects.toBe(starting.signal.reason);
    expect(await readFile(entry, "utf8")).toBe(source);
    expect(document.view.status).toBe("ready");
    expect(document.frame?.snapshot.name).toBe("Ready");
    await expect(ProjectDocument.open({ entry: ready }, starting.signal)).rejects.toBe(starting.signal.reason);
    const view = document.view;
    const song = view.files.find((file) => file.path === view.entry)!;
    await document.changeCode(view.revision, song.path, song.text.replace("setTempo(120)", "setTempo(147)"));
    expect(document.frame?.snapshot.tempoMap[0]?.bpm).toBe(147);
    await document.save(document.view.revision);
    document.close();
    document = await ProjectDocument.open({ entry: ready });
    expect(document.frame?.snapshot.tempoMap[0]?.bpm).toBe(147);
  } finally {
    starting.abort();
    document?.close();
    await rm(root, { recursive: true, force: true });
  }
});
