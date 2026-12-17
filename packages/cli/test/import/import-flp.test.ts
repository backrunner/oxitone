import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { importProject, listImportFormats } from "@oxitone/native";
import { ProjectDocument } from "../../src/source/index.js";
import { makeCompositeFlp, makeMiniWav, makeRichFlp } from "./flp-fixture.js";

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

afterEach(() => {
  for (const dir of tempDirs.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

describe("Rust FLP importer -> Oxitone TypeScript project", () => {
  it("lists flp format and emits a TS project that evaluates and compiles in ProjectDocument", async () => {
    const formats = listImportFormats();
    expect(formats.some((f) => f.formatId === "flp")).toBe(true);

    const root = makeTempDir("oxitone-import-flp-");
    const flpPath = join(root, "hook.flp");
    const outDir = join(root, "project");
    writeFileSync(flpPath, makeCompositeFlp());

    const result = importProject({
      format: "flp",
      inputPath: flpPath,
      outputDir: outDir,
      outputFormat: "both",
      verify: true,
    });

    expect(result.report.verified).toBe(true);
    expect(result.tsEntry).toBeDefined();
    expect(result.snapshotPath).toBeDefined();

    const doc = await ProjectDocument.open({ entry: outDir });
    try {
      expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
      const snapshot = doc.frame?.snapshot;
      expect(snapshot?.name).toBe("TS Roundtrip Song");
      expect(snapshot?.tempoMap[0]?.bpm).toBe(126);
      expect(snapshot?.channels.length).toBe(2);
      expect(snapshot?.patterns.some((p) => (p.parts?.length ?? 0) === 2)).toBe(true);

      const songSource = readFileSync(join(outDir, "src", "song.ts"), "utf8");
      expect(songSource).toContain("TS Roundtrip Song");
    } finally {
      doc.close();
    }
  });

  it("evaluates generated TS project with sampler, sidechain bus, and Bezier Playlist automation", async () => {
    const root = makeTempDir("oxitone-import-flp-rich-");
    const samplePath = join(root, "kick.wav");
    const flpPath = join(root, "rich.flp");
    const outDir = join(root, "project");
    writeFileSync(samplePath, makeMiniWav());
    writeFileSync(flpPath, makeRichFlp("kick.wav"));

    const result = importProject({
      inputPath: flpPath,
      outputDir: outDir,
      outputFormat: "ts",
      sampleSearchDirs: [root],
      verify: true,
    });
    expect(result.report.verified).toBe(true);
    expect(result.report.summary.samples).toBe(1);
    expect(result.report.summary.automationClips).toBe(1);

    const doc = await ProjectDocument.open({ entry: outDir });
    try {
      expect(doc.view.status, doc.view.diagnostic?.message).toBe("ready");
      const snapshot = doc.frame?.snapshot;
      expect(snapshot?.samples.length).toBe(1);
      expect(snapshot?.channels[0]?.instrument.pluginId).toBe("oxitone.sampler");
      expect(snapshot?.mixerChannels.some((b) => b.sends.some((s) => s.sidechain === true && s.ratio === 1))).toBe(
        true,
      );
      expect(snapshot?.mixerChannels.some((b) => b.inserts.some((e) => e.pluginId === "oxitone.compressor"))).toBe(
        true,
      );
      expect(snapshot?.automation.length).toBe(1);
      expect(snapshot?.automationClips?.length).toBe(1);
    } finally {
      doc.close();
    }
  });
});
