import { expect, it } from "vitest";
import { beatFromWire, drumkitStateSchema, multisamplerStateSchema } from "@oxitone/protocol";
import { createDubstepSong } from "../../src/song.js";

it("puts the layered kick on the downbeat and the layered snare on its backbeat in both drops", () => {
  const s = createDubstepSong().snapshot();
  const clips = (name: string, layers: readonly string[]) => {
    const track = s.tracks.find((t) => t.name === name)!;
    expect(track.channelIds.map((id) => s.channels.find((c) => c.id === id)!.name)).toEqual(layers);
    return s.patternClips
      .filter((c) => c.trackId === track.id)
      .map((c) => ({
        bar: beatFromWire(c.startBeat) / 4,
        notes: s.patterns.find((p) => p.id === c.patternId)!.notes,
      }));
  };
  const kicks = clips("Kick", ["EDM · punch kick", "Click · kick attack"]),
    snares = clips("Half-time snare", ["Circuit · snare body", "EDM · snare", "Air · snare tail"]),
    rolls = clips("Build · accelerating snare roll", ["Circuit · build snare roll"]);
  for (const start of [24, 72]) {
    for (let b = start; b < start + 16; b++) {
      const kick = kicks.find((c) => c.bar === b)!.notes,
        snare = snares.find((c) => c.bar === b)!.notes;
      // Half time has its backbeat on three. Four bars of Drop II run four on the floor with two and four.
      const floor = b >= 80 && b < 84;
      expect(kick.every((n) => n.pitch === 36 && (floor || beatFromWire(n.start) !== 2))).toBe(true);
      expect(kick.some((n) => beatFromWire(n.start) === 0)).toBe(true);
      expect(snare.every((n) => n.pitch === 38)).toBe(true);
      const accents = snare.filter((n) => n.velocity > 0.5);
      expect(accents.map((n) => beatFromWire(n.start))).toEqual(floor ? [1, 3] : [2]);
    }
    const build = rolls.filter((c) => c.bar >= start - 8 && c.bar < start).sort((a, b) => a.bar - b.bar);
    expect(build.map((c) => c.notes.length)).toEqual([4, 4, 4, 4, 8, 8, 16, 16]);
    expect(build.at(-1)!.notes.every((n) => beatFromWire(n.start) + beatFromWire(n.duration) < 3)).toBe(true);
  }
});

it("maps every played acoustic key and sampled drum hit to one real key/velocity region", () => {
  const s = createDubstepSong().snapshot();
  const expectedRoles = new Map([
    [36, "kick"],
    [37, "snare"],
    [38, "snare"],
    [39, "snare"],
    [41, "tom"],
    [42, "hat"],
    [44, "hat"],
    [45, "tom"],
    [46, "hat"],
    [48, "tom"],
    [49, "cymbal"],
    [50, "tom"],
    [51, "cymbal"],
    [54, "cymbal"],
    [57, "cymbal"],
  ]);
  const samples = new Set(s.samples.map((sample) => sample.id));
  for (const channel of s.channels) {
    const ins = channel.instrument,
      isKit = ins.pluginId === "oxitone.drumkit";
    if (!isKit && ins.pluginId !== "oxitone.multisampler") continue;
    const { regions } = isKit ? drumkitStateSchema.parse(ins.state) : multisamplerStateSchema.parse(ins.state);
    const tracks = s.tracks.filter((t) => t.channelIds.includes(channel.id));
    const clips = s.patternClips.filter((c) => tracks.some((t) => t.id === c.trackId));
    for (const clip of clips) {
      const pattern = s.patterns.find((p) => p.id === clip.patternId)!;
      for (const n of pattern.notes) {
        const v = Math.max(1, Math.round(n.velocity * 127));
        const hits = regions.filter(
          (r) =>
            r.keyRange[0] <= n.pitch && n.pitch <= r.keyRange[1] && r.velocityRange[0] <= v && v <= r.velocityRange[1],
        );
        expect(hits, `${channel.name} key ${n.pitch} velocity ${v}`).toHaveLength(1);
        expect(samples.has(ins.resources![hits[0]!.resource]!)).toBe(true);
        if (isKit) expect(hits[0]).toMatchObject({ role: expectedRoles.get(n.pitch) });
        // The piano has a recorded root every minor third.
        if (channel.name?.includes("Piano")) expect(Math.abs(n.pitch - hits[0]!.rootKey)).toBeLessThanOrEqual(1);
      }
    }
  }
});
