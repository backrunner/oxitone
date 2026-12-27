/**
 * Integration tests for FL-aligned Playlist tempo automation clips
 * and multi-format / high-sample-rate audio export via the native addon.
 */
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { Pattern, Project } from "../../src/index.js";

function tempoValueForBpm(bpm: number): number {
  return Math.log(bpm / 20) / Math.log(999 / 20);
}

describe("playlist project tempo automation", () => {
  it("builds Playlist automation clips targeting project tempo and rejects overlaps", () => {
    const project = new Project({ seed: 7 });
    project.setTempo(100);
    project.automateParameter({
      target: { kind: "project" },
      scope: "project",
      parameter: "tempo",
      value: tempoValueForBpm(140),
      interpolation: "step",
      startBeat: 2,
      durationBeats: 4,
      trackName: "Tempo Automation",
    });

    const snapshot = project.snapshot();
    expect(snapshot.automation).toHaveLength(1);
    expect(snapshot.automation[0]!.playback).toBe("playlist");
    expect(snapshot.automation[0]!.target).toEqual({
      entityId: project.id,
      parameterId: "tempo",
    });
    expect(snapshot.automationClips).toHaveLength(1);
    expect(snapshot.automationClips![0]!.laneId).toBe(snapshot.automation[0]!.id);

    // Overlapping a second clip targeting project tempo on another range overlap throws TempoAutomationConflict.
    expect(() =>
      project.automateParameter({
        target: { kind: "project" },
        scope: "project",
        parameter: "tempo",
        value: tempoValueForBpm(180),
        startBeat: 4,
        durationBeats: 4,
        trackName: "Tempo Overlap",
      }),
    ).toThrowError(OxitoneError);

    try {
      project.automateParameter({
        target: { kind: "project" },
        scope: "project",
        parameter: "tempo",
        value: tempoValueForBpm(180),
        startBeat: 4,
        durationBeats: 4,
        trackName: "Tempo Overlap",
      });
    } catch (error) {
      expect((error as OxitoneError).code).toBe(ErrorCode.TempoAutomationConflict);
    }
    expect(project.snapshot()).toEqual(snapshot);
  });
});

describe("multi-format native audio export", () => {
  it("renders WAV, FLAC, MP3, and OGG in one pass and auto-downsamples high-rate lossy formats", async () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-core-export-"));
    try {
      const project = new Project({ seed: 11, sampleRate: 192_000 });
      project.setTempo(120);
      const ch = project.addChannel({ name: "lead" });
      const tr = project.addTrack("lead").use(ch);
      const pat = new Pattern({
        lengthBeats: 2,
        notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.9 }],
      });
      tr.add(pat).at({ bar: 1 });

      const formats = [
        { format: "wav" as const, path: join(dir, "out.wav"), bitDepth: 24 as const },
        {
          format: "flac" as const,
          path: join(dir, "out.flac"),
          bitDepth: 16 as const,
          compressionLevel: 4,
        },
        { format: "mp3" as const, path: join(dir, "out.mp3"), bitrateKbps: 192 },
        { format: "ogg" as const, path: join(dir, "out.ogg"), quality: 0.6 },
        ...(process.platform === "darwin"
          ? [
              { format: "m4a" as const, path: join(dir, "out.m4a"), bitrateKbps: 192 },
              { format: "aac" as const, path: join(dir, "out.aac"), bitrateKbps: 160 },
            ]
          : []),
      ];

      const report = await project.renderAudio({
        path: join(dir, "out.wav"),
        resampleQuality: "512-sinc",
        formats,
      });

      expect(report.files).toHaveLength(formats.length);
      const byFmt = new Map(report.files.map((f) => [f.format, f]));
      expect(byFmt.get("wav")?.sampleRate).toBe(192_000);
      expect(byFmt.get("flac")?.sampleRate).toBe(192_000);
      expect(byFmt.get("mp3")?.sampleRate).toBe(48_000);
      expect(byFmt.get("ogg")?.sampleRate).toBe(192_000);
      expect(readFileSync(join(dir, "out.wav")).subarray(0, 4).toString("ascii")).toBe("RIFF");
      expect(readFileSync(join(dir, "out.flac")).subarray(0, 4).toString("ascii")).toBe("fLaC");
      expect(readFileSync(join(dir, "out.ogg")).subarray(0, 4).toString("ascii")).toBe("OggS");
      expect(existsSync(join(dir, "out.mp3"))).toBe(true);
      if (process.platform === "darwin") {
        expect(byFmt.get("m4a")?.sampleRate).toBe(48_000);
        expect(byFmt.get("aac")?.sampleRate).toBe(48_000);
        expect(existsSync(join(dir, "out.m4a"))).toBe(true);
        expect(existsSync(join(dir, "out.aac"))).toBe(true);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
