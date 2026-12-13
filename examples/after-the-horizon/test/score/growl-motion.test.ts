import { expect, it } from "vitest";
import { form } from "../../src/score/form.js";
import { harmonyAt } from "../../src/score/harmony.js";
import { undertow } from "../../src/score/undertow.js";
import { createDubstepSong } from "../../src/song.js";
import { at, events, laneCurves } from "../helpers/score.js";

const s = createDubstepSong().snapshot();
const channel = (name: string) => s.channels.find((c) => c.name === name)!;
const start = form.dropII * 4;
const end = form.finale * 4;
const part = (name: string) => events(s, name).filter((n) => n.t >= start && n.t < end);
const pulls = part("Growl · talking bass");

it("answers Drop I's hook in the same key and rhythm with a full bar for each bass reply", () => {
  const lead = part("Lead · horizon theme");
  const prism = part("Prism · lower hook");
  const chords = part("Supersaw chords");
  const roots = [30, 30, 26, 26, 33, 33, 28, 28];
  expect(undertow).toHaveLength(roots.length);
  for (const [i, root] of roots.entries()) {
    const beat = start + i * 4;
    const chord = harmonyAt(form.dropII + i);
    expect(chord.bass).toBe(root);
    for (const section of [form.dropI, form.finale]) {
      const reference = harmonyAt(section + i);
      expect(chord.bass % 12).toBe(reference.bass % 12);
      expect(chord.inner).toEqual(reference.inner);
      expect(chord.sky).toEqual(reference.sky);
    }
    const inBar = (n: { t: number }) => n.t >= beat && n.t < beat + 4;
    const starts = (notes: { t: number }[]) => [...new Set(notes.filter(inBar).map((n) => n.t - beat))];
    const calls = i % 2 === 0;
    const expected = calls ? [0, 1.5, 3] : [];
    expect(starts(lead)).toEqual(i === 7 ? [3, 3.5] : expected);
    expect(starts(chords)).toEqual(i === 7 ? [3] : expected);
    expect(starts(part("Voice · calls and echoes"))).toEqual(expected);
    expect(pulls.find(inBar)!.t - beat).toBe(calls ? 3.5 : 0);
    expect(starts(part("Half-time snare"))).toEqual([2]);
    expect(starts(part("Kick"))).toEqual(undertow[i]!.kicks);
  }
  const line = events(s, "Lead · horizon theme");
  for (const phrase of [form.dropI, form.dropII, form.finale]) {
    for (const [offset, notes] of [
      [0, [73, 76, 78]],
      [5, [73, 76, 81]],
    ] as const) {
      const beat = (phrase + (phrase === form.dropII && offset ? 4 : offset)) * 4;
      expect(line.filter((n) => n.t >= beat && n.t < beat + 4).map((n) => n.pitch)).toEqual(notes);
    }
  }
  expect(prism.length).toBeGreaterThan(lead.length);
  for (const n of prism) {
    expect(lead.some((l) => n.t >= l.t && n.t + n.duration <= l.t + l.duration && n.pitch === l.pitch - 12)).toBe(true);
    expect(n.duration).toBeGreaterThan(0);
  }
});

it("keeps both lead octaves clear of held semitones in the four saw layers", () => {
  const melody = [...part("Lead · horizon theme"), ...part("Prism · lower hook")];
  for (const [name, transpose] of [
    ["Supersaw chords", 0],
    ["Supersaw · inner triad", 0],
    ["Supersaw · octave shimmer", 12],
    ["Supersaw · low fifths", 0],
  ] as const) {
    for (const chord of part(name)) {
      for (const lead of melody) {
        const overlap = Math.min(lead.t + lead.duration, chord.t + chord.duration) - Math.max(lead.t, chord.t);
        if (overlap > 0.25)
          expect(Math.abs(lead.pitch - (chord.pitch + transpose)), `${name} at beat ${lead.t}`).not.toBe(1);
      }
    }
  }
});

it("keeps one talking voice over a sustained reese and mono root", () => {
  const sine = part("Pressure · drop sub");
  const low = part("Surge · gated reese");
  const front = ["Lead · horizon theme", "Prism · lower hook", "Voice · calls and echoes", "Supersaw chords"].flatMap(
    part,
  );
  for (const name of [
    "Sub",
    "Bassline · harmonic weight",
    "Growl · yoi replies",
    "Growl · wub replies",
    "Growl · screech accents",
  ])
    expect(part(name)).toEqual([]);
  for (const name of ["Pressure · drop sub", "Surge · gated reese", "Prism · lower hook"])
    expect(events(s, name)).toEqual(part(name));
  expect(pulls).toHaveLength(12);
  for (const [i, n] of pulls.entries()) {
    const root = harmonyAt(Math.floor(n.t / 4)).bass;
    if (i) expect(n.t).toBeGreaterThan(pulls[i - 1]!.t + pulls[i - 1]!.duration);
    expect(n.pitch).toBe(root);
    const onset = n.t % 4;
    expect(onset + n.duration <= 1.85 || onset >= 2.25).toBe(true);
    expect(front.every((m) => m.t >= n.t + n.duration || m.t + m.duration <= n.t)).toBe(true);
    for (const [notes, pitch] of [
      [sine, root],
      [low, root + 12],
    ] as const)
      expect(notes.some((m) => m.pitch === pitch && m.t <= n.t && m.t + m.duration >= n.t + n.duration - 1e-8)).toBe(
        true,
      );
  }
  for (const [i, bar] of undertow.entries()) {
    const base = start + 4 * i;
    const hits = pulls.filter((n) => n.t >= base && n.t < base + 4);
    expect(hits.map((n) => n.t - base)).toEqual(i % 2 === 0 ? [3.5] : [0, 2.25]);
    expect(hits.map((n) => n.duration)).toEqual(bar.pulls.map((p) => p.length));
  }
  expect(sine).toHaveLength(8);
  for (const [i, n] of sine.entries()) {
    expect(n.t).toBe(start + i * 4);
    expect(n.duration).toBeCloseTo(i === 3 ? 3.41 : 3.92);
  }
  expect(low.every((n) => (n.t % 4) + n.duration < 2 || n.t % 4 > 2)).toBe(true);
  expect(pulls.at(-1)!.t + pulls.at(-1)!.duration).toBeLessThan(end - 0.75);
});

it("opens the reese with the chords and follows the same vowel shape through the bass bars", () => {
  const low = channel("Undertow · Surge");
  expect(low.mixerChannelId).toBe(channel("Foundation · harmonic bassline").mixerChannelId);
  expect(low.instrument.parameters["oscA.unison"]).toBeGreaterThan(1);
  const [weight] = laneCurves(s, low.name!, "macro1");
  for (const n of part("Supersaw chords")) {
    expect(at(weight!.points, n.t + n.duration * 0.45)).toBeGreaterThan(0.65);
  }
  const [open] = laneCurves(s, "Growl · talk", "macro3");
  for (const p of open!.points.filter((p) => p.beat < end)) {
    const value = at(weight!.points, p.beat);
    if (p.value === 1) expect(value).toBeGreaterThan(0.5);
    if (p.value < 0.2) expect(value).toBeLessThan(0.1);
  }
});

it("connects the last growl to the chorus over a held E, repeating the G# and B upbeat into C#", () => {
  const pickup = events(s, "Lead · horizon theme").filter((n) => n.t >= end - 1 && n.t <= end);
  expect(pickup.map((n) => n.pitch)).toEqual([68, 71, 73]);
  const upbeat = events(s, "Lead · horizon theme").filter((n) => n.t >= start - 2 && n.t < start);
  expect(upbeat.map((n) => n.pitch)).toEqual([68, 71]);
  const held = events(s, "Inner strings · common tones").filter((n) => n.t < end && n.t + n.duration > end);
  expect(held.map((n) => n.pitch)).toEqual([64]);
  expect(part("Toms · phrase fills").every((n) => n.t + n.duration < end - 1)).toBe(true);
  const lastPull = pulls.at(-1)!;
  expect(pickup[0]!.t).toBeGreaterThan(lastPull.t + lastPull.duration);
  const pedal = part("Pressure · drop sub").at(-1)!;
  expect(pedal.pitch).toBe(28);
  expect(end - pedal.t - pedal.duration).toBeLessThan(0.1);
  expect(events(s, "Sub").find((n) => n.t === end)?.pitch).toBe(30);
});

it("varies only the number and spacing of pulses within the four bass replies", () => {
  const talk = channel("Growl · talk");
  const eq = talk.effectChain.findIndex((fx) => fx.pluginId === "oxitone.eq");
  const points = (parameter: string) => laneCurves(s, talk.name!, parameter)[0]!.points;
  const first = points(`insert.${eq}.parameter.band2.freqHz`);
  const second = points(`insert.${eq}.parameter.band3.freqHz`);
  const level = points("level");
  const open = points("macro3");
  for (const path of [first, second, level]) expect(path.map((p) => p.beat)).toEqual(open.map((p) => p.beat));

  const counts = [
    [2, 2],
    [1, 2],
    [3, 2],
    [2, 1],
  ];
  for (const [i, expected] of counts.entries()) {
    const beat = start + i * 8 + 4;
    const hits = pulls.filter((n) => n.t >= beat && n.t < beat + 4);
    for (const [j, hit] of hits.entries()) {
      const pulses = open.filter((p) => p.beat >= hit.t && p.beat <= hit.t + hit.duration + 1e-8);
      const peaks = pulses.filter((p) => p.value === 1);
      expect(peaks).toHaveLength(expected[j]!);
      expect(pulses[0]!.value).toBeLessThan(0.2);
      expect(pulses.at(-1)!.value).toBeLessThan(0.2);
      for (const p of pulses) {
        const gain = (2 * at(level, p.beat)) / talk.level;
        if (p.value < 0.2) expect(gain).toBeLessThan(0.35);
        if (p.value === 1) {
          expect(gain).toBeGreaterThan(1);
          expect(20 * 1000 ** at(first, p.beat)).toBeCloseTo(760);
          expect(20 * 1000 ** at(second, p.beat)).toBeCloseTo(1250);
        }
      }
    }
  }
});

it("keeps a centred saw and three detuned pairs on the same pitch bend and envelope as Talk", () => {
  const saw = channel("Growl · supersaw").instrument.parameters;
  const vowel = channel("Growl · talk").instrument.parameters;
  expect(saw).toMatchObject({
    "oscA.wavetable": 1,
    "oscB.wavetable": 1,
    "oscA.octave": 1,
    "oscB.octave": 1,
    "oscB.unison": 6,
    "oscB.detune": 12,
  });
  expect(saw["oscA.unison"] ?? 1).toBe(1);
  expect(saw.fm ?? 0).toBe(0);
  expect(saw["noise.level"] ?? 0).toBe(0);
  for (const key of Object.keys(vowel).filter((k) => /^(amp|modEnv|mod\.0)\./.test(k)))
    expect(saw[key], key).toEqual(vowel[key]);
});

it("matches the supersaw and vowel faders on every pulse and releases the body with each answer", () => {
  const track = s.tracks.find((t) => t.name === "Growl · talking bass")!;
  const saw = channel("Growl · supersaw");
  const talk = channel("Growl · talk");
  expect(track.channelIds).toEqual([talk.id, saw.id]);
  expect(laneCurves(s, saw.name!, "macro1")).toEqual(laneCurves(s, talk.name!, "macro3"));
  const gain = laneCurves(s, saw.name!, "level")[0]!.points;
  const voice = laneCurves(s, talk.name!, "level")[0]!.points;
  expect(gain.map((p) => p.beat)).toEqual(voice.map((p) => p.beat));
  for (const [i, point] of gain.entries()) {
    if (point.beat < end) expect(point.value / saw.level).toBeCloseTo(voice[i]!.value / talk.level);
  }
  const body = part("Surge · gated reese");
  for (const hit of pulls) {
    if (hit.t % 4 === 3.5) continue;
    const note = body.find((n) => n.t === hit.t)!;
    expect(note.duration).toBeCloseTo(hit.duration);
  }
  expect(gain.filter((p) => p.beat >= end).every((p) => p.value === 0)).toBe(true);
});

it("dips the chord hall on each handoff and recovers by the next backbeat", () => {
  const dips = laneCurves(s, "Hall · filtered return", "level").find((c) => c.interpolation === "smooth")!;
  for (const pickup of pulls.filter((p) => p.t % 4 === 3.5)) {
    expect(at(dips.points, pickup.t)).toBeCloseTo(0.5);
    expect(at(dips.points, pickup.t + 2.2)).toBeCloseTo(1);
  }
});

it("moves the supersaw's broad mid boost with the upper vowel over a smaller range", () => {
  const hz = (name: string, band: number) => {
    const slot = channel(name).effectChain.findIndex((fx) => fx.pluginId === "oxitone.eq");
    const [curve] = laneCurves(s, name, `insert.${slot}.parameter.band${band}.freqHz`);
    return curve!.points.filter((p) => p.beat < end).map((p) => ({ beat: p.beat, hz: 20 * 1000 ** p.value }));
  };
  const upper = hz("Growl · talk", 3);
  const mid = hz("Growl · supersaw", 2);
  expect(mid.map((p) => p.beat)).toEqual(upper.map((p) => p.beat));
  for (const [i, p] of mid.entries()) expect(p.hz).toBeCloseTo(930 + upper[i]!.hz / 2);
});
