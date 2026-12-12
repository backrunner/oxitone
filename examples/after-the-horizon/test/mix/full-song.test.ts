import { expect, it } from "vitest";
import { beatFromWire, multisamplerStateSchema } from "@oxitone/protocol";
import { dropStarts, form } from "../../src/score/form.js";
import { createDubstepSong, dubstep } from "../../src/song.js";
import { midiSnapshot } from "../../src/export/midi-export.js";
import { events as trackEvents, score } from "../helpers/score.js";

it("builds a deterministic full song with a role for every channel and every section", () => {
  const s = createDubstepSong().snapshot();
  expect(s).toEqual(createDubstepSong().snapshot());
  expect(new Set(s.channels.map((c) => c.instrument.pluginId))).toEqual(
    new Set([
      "oxitone.wavetable",
      "oxitone.additive",
      "oxitone.noise",
      "oxitone.multisampler",
      "oxitone.drumkit",
      "example.drums",
    ]),
  );
  expect(s.markers).toHaveLength(dubstep.sections.length);
  const starts = s.patternClips.map((c) => beatFromWire(c.startBeat));
  const ends = s.patternClips.map(
    (c) => beatFromWire(c.startBeat) + beatFromWire(s.patterns.find((p) => p.id === c.patternId)!.lengthBeats),
  );
  expect(Math.max(...ends)).toBe(dubstep.bars * 4);
  for (const [i, [, sectionStart]] of dubstep.sections.entries()) {
    const end = dubstep.sections[i + 1]?.[1] ?? dubstep.bars;
    expect(starts.some((beat) => beat >= sectionStart * 4 && beat < end * 4)).toBe(true);
  }
  for (const c of s.channels) {
    const tracks = s.tracks.filter((t) => t.channelIds.includes(c.id));
    expect(
      tracks.some((t) => s.patternClips.some((clip) => clip.trackId === t.id)),
      c.name,
    ).toBe(true);
  }
  for (const pattern of s.patterns)
    for (const n of pattern.notes) {
      expect(beatFromWire(n.duration)).toBeGreaterThan(0);
      expect(beatFromWire(n.start) + beatFromWire(n.duration)).toBeLessThanOrEqual(
        beatFromWire(pattern.lengthBeats) + 1e-9,
      );
    }
});

it("hands the melody to piano and sustains inner voices across the break, its build and the reprise", () => {
  const s = createDubstepSong().snapshot();
  const events = (name: string) => trackEvents(s, name);
  const crossing = (name: string, at: number) => events(name).filter((n) => n.t < at * 4 && n.t + n.duration > at * 4);
  for (const at of [form.breakdown, form.buildII, form.reprise])
    expect(crossing("Inner strings · common tones", at).length).toBeGreaterThan(0);
  // Each piano starts on the bar line where the drop lands, after the last note of the lead.
  for (const [t, b] of [
    ["Grand Piano · breakdown", form.breakdown],
    ["Soft Piano · first light", form.reprise],
  ] as const) {
    expect(events(t).filter((n) => n.t >= (b - 2) * 4 && n.t < b * 4)).toEqual([]);
    expect(events(t).filter((n) => n.t === b * 4).length).toBeGreaterThanOrEqual(2);
    const lastLead = events("Lead · horizon theme").filter((n) => n.t >= (b - 1) * 4 && n.t < b * 4);
    expect(lastLead.length).toBeGreaterThan(0);
    expect(lastLead.every((n) => n.t + n.duration <= b * 4)).toBe(true);
  }
  // The cellos enter in the fifth bar of the break and descend by step under the piano.
  const descent = events("Cellos · lower line").filter((n) => n.t >= form.breakdown * 4 && n.t < form.buildII * 4);
  expect(descent.map((n) => [n.t / 4, n.pitch])).toEqual(
    [57, 56, 54, 52, 50, 52].map((pitch, i) => [form.breakdown + 4 + 2 * i, pitch]),
  );
  // The violins climb under the final chorus and reach A5 two bars before the reprise.
  const bow = events("Violins · upper line").filter((n) => n.t >= form.finale * 4 && n.t < (form.reprise - 2) * 4);
  expect(bow.map((n) => n.pitch)).toEqual([73, 76, 78, 80, 81]);
  const chorusRoots = [30, 38, 33, 28];
  const breakBass = score(s, "Grand Piano · breakdown")
    .filter((c) => c.bar >= form.breakdown && c.bar < form.buildII)
    .map((c) => Math.min(...c.notes.filter((n) => n.start === 0).map((n) => n.pitch)));
  expect(breakBass).toEqual([38, 37, 42, 40, 38, 37, 47, 40]);
  expect(breakBass.slice(0, 4)).not.toEqual(chorusRoots.map((k) => k + 12));
  const lastBar = events("Grand Piano · breakdown").filter(
    (n) => n.t < form.buildII * 4 && n.t + n.duration > (form.buildII - 1) * 4,
  );
  expect(lastBar.some((n) => n.pitch === 68)).toBe(true);
  expect(lastBar.some((n) => n.pitch === 69)).toBe(false);
  const guitar = score(s, "Clean Guitar · picked answer");
  expect(guitar.find((c) => c.bar === 55)!.notes.map((n) => n.start)).toEqual(
    guitar.find((c) => c.bar === 56)!.notes.map((n) => n.start),
  );
  const cadence = s.patterns.find((p) => p.name === "F# · home")!;
  expect(cadence.notes.map((n) => n.pitch)).toEqual([42, 49, 57, 66]);
  expect(cadence.notes.every((n) => beatFromWire(n.start) < 0.2 && beatFromWire(n.duration) > 7)).toBe(true);
});

it("keeps a single piano performance per bar and preserves the first hammer attack", () => {
  const s = createDubstepSong().snapshot();
  const piano = s.channels.filter((c) => c.name?.startsWith("Soft Piano") || c.name?.startsWith("Grand Piano"));
  const pianoTracks = s.tracks.filter((t) => piano.some((c) => t.channelIds.includes(c.id)));
  const clips = s.patternClips.filter((c) => pianoTracks.some((t) => t.id === c.trackId));
  expect(new Set(clips.map((c) => beatFromWire(c.startBeat))).size).toBe(clips.length);
  for (const track of pianoTracks) {
    for (const clip of score(s, track.name!)) {
      for (const [i, n] of clip.notes.entries()) {
        const collisions = clip.notes
          .slice(i + 1)
          .filter((m) => n.pitch === m.pitch && n.start < m.start + m.duration && m.start < n.start + n.duration);
        expect(collisions).toEqual([]);
      }
    }
  }
  // Each piano track plays one performance through a close pair and a hall pair of microphones.
  for (const [track, name] of [
    ["Soft Piano · first light", "Soft Piano"],
    ["Grand Piano · breakdown", "Grand Piano"],
  ] as const) {
    const pairs = s.tracks.find((t) => t.name === track)!.channelIds.map((id) => s.channels.find((c) => c.id === id)!);
    expect(pairs.map((c) => c.name)).toEqual([`${name} · close pair`, `${name} · hall pair`]);
    const [close, hall] = pairs.map((c) =>
      multisamplerStateSchema.parse(c.instrument.state).regions.map((r) => [r.rootKey, r.keyRange, r.velocityRange]),
    );
    expect(hall).toEqual(close);
    expect(pairs[1]!.level / pairs[0]!.level).toBeCloseTo(0.14);
    expect(pairs[0]!.effectChain[0]).toMatchObject({
      pluginId: "oxitone.utility",
      parameters: { width: 0.12, gainDb: 9 },
    });
    expect(pairs[1]!.effectChain[0]).toMatchObject({
      pluginId: "oxitone.utility",
      parameters: { width: 0.7, gainDb: 9 },
    });
    expect(pairs[1]!.effectChain[1]).toMatchObject({ pluginId: "oxitone.filter", parameters: { mode: 1 } });
  }
  // A centred stage passes at unity, so the master needs no make-up of its own.
  expect(s.mixerChannels.find((c) => c.id === "mix_master")!.level).toBe(1);
  expect(
    s.automation.find((a) => a.target.entityId === "mix_master" && a.target.parameterId === "level"),
  ).toBeUndefined();
});

it("establishes F# minor, hands the pulse to the piano and brings the half-time kit in one piece at a time", () => {
  const s = createDubstepSong().snapshot();
  const pulse = score(s, "Orbit · signature pulse");
  expect(pulse[0]!.notes.map((n) => [n.start, n.pitch])).toEqual([
    [0, 61],
    [1.5, 64],
    [3, 66],
  ]);
  expect(pulse[1]!.notes.map((n) => n.start)).toEqual([3.5]);
  const opening = score(s, "Soft Piano · first light")[0]!.notes;
  expect(opening.filter((n) => n.start < 0.1).map((n) => n.pitch)).toEqual([42, 57]);
  expect(opening.filter((n) => n.start >= 4).map((n) => n.pitch)).toEqual([69, 68, 66]);
  for (const clip of score(s, "Soft Piano · first light").filter((c) => c.bar < 16)) {
    const answer = clip.notes.filter((n) => n.start >= 4);
    for (const [i, n] of answer.slice(1).entries()) {
      const previous = answer[i]!;
      expect(previous.start + previous.duration).toBeLessThan(n.start);
    }
  }
  expect(["Kick", "Hats · pocket", "Half-time snare"].map((name) => score(s, name)[0]!.bar)).toEqual([4, 5, 6]);
  expect(score(s, "Half-time snare")[0]!.notes[0]!.start).toBe(2);
  expect(score(s, "Clean Guitar · picked answer")[0]!.bar).toBe(form.intro + 4);
  expect(pulse.find((c) => c.bar === form.reprise + 1)!.notes[0]!.start).toBe(1.5);
});

it("resolves the E suspension in both builds, then clears the last beat before each drop", () => {
  const s = createDubstepSong().snapshot();
  const saw = score(s, "Supersaw · build swell");
  for (const start of dropStarts) {
    const notes = saw.find((c) => c.bar === start - 2)!.notes;
    expect(notes.filter((n) => n.duration > 5.9).map((n) => n.pitch)).toEqual([59, 64]);
    expect(notes.find((n) => n.pitch === 69)!.duration).toBeLessThan(4);
    expect(notes.find((n) => n.pitch === 68)!.start).toBe(4);
    // Risers, roll, chords and pickups all stop. The downbeat arrives out of silence.
    for (const track of s.tracks)
      for (const n of trackEvents(s, track.name!))
        expect(n.t >= start * 4 || n.t + n.duration <= start * 4 - 0.9, track.name).toBe(true);
  }
  const violins = score(s, "Violins · upper line");
  for (const [bar, pitch] of [
    [14, 68],
    [18, 66],
    [68, 74],
  ] as const)
    expect(violins.find((c) => c.bar === bar)!.notes[0]!.pitch).toBe(pitch);
});

it("assigns GM percussion to channel 10 only in the MIDI export copy", () => {
  const source = createDubstepSong().snapshot(),
    original = structuredClone(source);
  const midi = midiSnapshot(source);
  expect(source).toEqual(original);
  expect(source.tracks.every((t) => t.midiChannel === undefined)).toBe(true);
  for (const t of midi.tracks) {
    const c = midi.channels.find((c) => t.channelIds.includes(c.id))!;
    const drums = c.instrument.pluginId === "example.drums" || c.instrument.pluginId === "oxitone.drumkit";
    expect(t.midiChannel).toBeGreaterThanOrEqual(1);
    expect(t.midiChannel).toBeLessThanOrEqual(16);
    expect(t.midiChannel === 10).toBe(drums);
  }
});
