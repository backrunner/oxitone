import { expect, it } from "vitest";
import { Project } from "@oxitone/core";
import { getSoundpackManifest } from "oxitone/soundpacks";
import { PIANO_SOUNDPACKS, songPianos } from "../../src/instruments/piano.js";

it("plays each recording with the edits of its soundpack, cut 6 s after the start it gives", () => {
  const project = new Project();
  songPianos(project);
  let normalized = 0;
  for (const id of Object.values(PIANO_SOUNDPACKS)) {
    for (const file of getSoundpackManifest(id).files) {
      const sample = project.samples.find((s) => s.assetUri.endsWith(`/${file.file}`));
      if (!sample) continue;
      const edits = sample.edits!;
      const start = BigInt(file.startFrame ?? 0);
      expect(BigInt(edits.startFrame ?? 0), file.file).toBe(start);
      expect(BigInt(edits.endFrame!), file.file).toBeLessThanOrEqual(start + BigInt(6 * file.sampleRate));
      expect(edits.normalize?.peakDb, file.file).toBe(file.normalizePeakDb);
      expect(edits.removeDc ?? false, file.file).toBe(file.removeDc ?? false);
      expect(edits.declip ?? false, file.file).toBe(file.declip ?? false);
      expect(edits.fadeOut, file.file).toBeDefined();
      if (file.normalizePeakDb !== undefined) normalized++;
    }
  }
  // The pianissimo of several roots is normalized by its soundpack.
  expect(normalized).toBeGreaterThan(0);
});
