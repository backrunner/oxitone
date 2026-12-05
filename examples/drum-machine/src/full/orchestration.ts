import type { Project } from "@oxitone/core";
import type { createMix } from "./mix.js";
import { guitarPicking, harpCascade } from "./phrasing.js";
import { bar, note } from "./shared.js";
import { horizonHook } from "./themes.js";

/** Acoustic pianos, post-rock clean guitar, concert harp, and orchestral string arrangement. */
export function createOrchestration(p: Project, mix: ReturnType<typeof createMix>) {
  const keysT = p.addTrack("Soft Piano · open voicings").use(mix.keys);
  const feltT = p.addTrack("Felt Piano · warm close bed").use(mix.felt);
  const themeT = p.addTrack("Soft Piano · horizon theme").use(mix.ornaments);
  const grandT = p.addTrack("Grand Piano · breakdown voicings").use(mix.grand);
  const guitarT = p.addTrack("Clean Guitar · post-rock arpeggio").use(mix.guitar);
  const harpT = p.addTrack("Concert Harp · phrase cascades").use(mix.harp);
  const violinT = p.addTrack("Violin Section · soaring strings").use(mix.violins);
  const celloT = p.addTrack("Cello Section · lyrical warmth").use(mix.cellos);

  return {
    write(b: number, chord: readonly number[], root: number) {
      const drop = (b >= 24 && b < 40) || (b >= 72 && b < 88);
      const build = (b >= 8 && b < 24) || (b >= 56 && b < 72);
      const buildPos = b < 24 ? b - 8 : b - 56;
      const end = b >= 96;
      const final = b === 103;
      const preDrop = b === 23 || b === 71;

      if (!drop && !(build && buildPos >= 12)) {
        bar(
          b >= 40 && b < 96 ? grandT : keysT,
          b,
          chord.map((pitch, i) => note(pitch, i * 0.018, final ? 2.5 : 2.9, 0.52 + i * 0.035)),
          "Piano · open voicing",
        );
      }
      if ((b < 8 || (b >= 40 && b < 56) || b >= 92) && !drop) {
        bar(
          feltT,
          b,
          chord
            .slice(0, 3)
            .map((pitch, i) => note(pitch, i * 0.025, final ? 2.8 : 3.4, (end ? 0.38 : 0.48) + i * 0.03)),
          "Felt · intimate bed",
        );
      }
      if (!drop && (!build || buildPos < 8) && b < 102) {
        const theme = horizonHook(b, -1).map((hit) => ({ ...hit, velocity: hit.velocity * (end ? 0.52 : 0.7) }));
        bar(
          themeT,
          b,
          b >= 40 && b < 48 ? theme.slice(0, b % 2 ? 1 : 2) : theme,
          b >= 40 && b < 48 ? "Horizon · distant fragment" : "Horizon · eight-bar piano theme",
        );
      }
      if (b === 102) bar(themeT, b, [note(78, 0, 3.4, 0.56)], "F# · home");

      if ((b >= 4 && b < 20) || (b >= 40 && b < 66) || (b >= 88 && b < 100)) {
        const energy = build ? 0.85 + buildPos * 0.012 : end ? 0.65 : 0.92;
        bar(guitarT, b, guitarPicking(chord, b, energy), "Guitar · post-rock picking");
      }

      if ([0, 4, 8, 16, 40, 44, 48, 52, 56, 88, 92, 96, 102].includes(b)) {
        bar(harpT, b, harpCascade(chord, b >= 96 || b === 0), "Harp · crystalline cascade");
      }

      const stringsInBuild = build && buildPos >= 4 && !preDrop;
      const stringsInBreak = b >= 44 && b < 56;
      const stringsInClimax = b >= 80 && b < 88;
      const stringsInReprise = b >= 88 && b < 96;
      if (stringsInBuild || stringsInBreak || stringsInClimax || stringsInReprise) {
        const dur = preDrop ? 2.6 : stringsInClimax && b === 87 ? 2.9 : 3.82;
        const vel = stringsInClimax ? 0.82 : stringsInBuild ? 0.46 + buildPos * 0.022 : 0.62;
        const highVoices = [chord[2]! + 12, chord[3]! + 12].map((p) => Math.min(82, Math.max(58, p)));
        bar(
          violinT,
          b,
          highVoices.map((p, i) => note(p, 0, dur, vel - i * 0.05)),
          stringsInClimax ? "Violins · drop climax counterline" : "Violins · cinematic sustain",
        );
        const lowPitch = Math.max(42, Math.min(62, root + 24));
        bar(
          celloT,
          b,
          [note(lowPitch, 0, dur, vel * 0.95), note(Math.min(64, chord[1]!), 0, dur, vel * 0.82)],
          "Cellos · deep orchestral foundation",
        );
      }
    },
  };
}
