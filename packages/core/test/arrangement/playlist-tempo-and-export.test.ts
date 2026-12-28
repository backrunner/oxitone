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
  it("reports each encoder's effective settings after resolving defaults and rate limits", async () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-settings-"));
    try {
      const project = new Project({ seed: 17, sampleRate: 8_000 });
      const { files } = await project.renderAudio({
        path: join(dir, "mix.wav"),
        end: { frames: "4096" },
        tailSeconds: 0,
        bitrateKbps: 320,
        formats: [
          { format: "wav" },
          { format: "flac" },
          { format: "mp3" },
          { format: "mp3", quality: 0 },
          ...(process.platform === "darwin" ? [{ format: "m4a" as const }] : []),
        ],
      });
      expect(files[0]).toMatchObject({ bitDepth: "float32", dither: "none" });
      expect(files[0]).not.toHaveProperty("flacStreamableSubset");
      expect(files[1]).toMatchObject({ bitDepth: 24, dither: "tpdf", flacStreamableSubset: true });
      expect(files[2]?.targetBitrateKbps).toBe(64);
      expect(files[3]).not.toHaveProperty("targetBitrateKbps");
      if (process.platform === "darwin") {
        expect(files[4]?.targetBitrateKbps).toBeLessThan(192);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("reports limited FLAC player compatibility without changing an unusual project rate", async () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-streaminfo-"));
    try {
      const project = new Project({ sampleRate: 96_001 });
      const { files } = await project.renderAudio({
        path: join(dir, "mix.flac"),
        format: "flac",
        end: { frames: "4097" },
        tailSeconds: 0,
      });
      expect(files).toHaveLength(1);
      expect(files[0]).toMatchObject({ sampleRate: 96_001, flacStreamableSubset: false });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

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
      expect(byFmt.get("wav")).toMatchObject({ sampleRate: 192_000, bitDepth: 24, dither: "tpdf" });
      expect(byFmt.get("flac")).toMatchObject({ sampleRate: 192_000, bitDepth: 16, dither: "tpdf" });
      expect(byFmt.get("mp3")).toMatchObject({ sampleRate: 48_000, targetBitrateKbps: 192 });
      expect(byFmt.get("mp3")).not.toHaveProperty("bitDepth");
      expect(byFmt.get("ogg")).not.toHaveProperty("dither");
      expect(byFmt.get("ogg")?.sampleRate).toBe(192_000);
      expect(readFileSync(join(dir, "out.wav")).subarray(0, 4).toString("ascii")).toBe("RIFF");
      expect(readFileSync(join(dir, "out.flac")).subarray(0, 4).toString("ascii")).toBe("fLaC");
      expect(readFileSync(join(dir, "out.ogg")).subarray(0, 4).toString("ascii")).toBe("OggS");
      expect(existsSync(join(dir, "out.mp3"))).toBe(true);
      if (process.platform === "darwin") {
        expect(byFmt.get("m4a")).toMatchObject({ sampleRate: 48_000, targetBitrateKbps: 192 });
        expect(byFmt.get("aac")).toMatchObject({ sampleRate: 48_000, targetBitrateKbps: 160 });
        expect(existsSync(join(dir, "out.m4a"))).toBe(true);
        expect(existsSync(join(dir, "out.aac"))).toBe(true);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
