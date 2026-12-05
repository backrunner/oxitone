import type { Project } from "@oxitone/core";
import type { createDrumMix } from "./drum-mix.js";
import { dropHats, dropPhrase } from "./phrasing.js";
import { bar, note, type Hit } from "./shared.js";

/** Hybrid synthetic + multi-sampled electronic/rock/orchestral percussion arrangement. */
export function createDrumArrangement(p: Project, d: ReturnType<typeof createDrumMix>) {
  const kick = p.addTrack("Kick").use(d.kick),
    click = p.addTrack("Kick · attack layer").use(d.click),
    electroKick = p.addTrack("Kick · electro punch layer").use(d.electroKick);
  const snare = p.addTrack("Half-time snare · crack").use(d.drums),
    body = p.addTrack("Snare · body layer").use(d.body),
    tail = p.addTrack("Snare · noise tail layer").use(d.tail),
    clap = p.addTrack("Clap · snare layer").use(d.clap),
    liveSnare = p.addTrack("Snare · live acoustic & rim").use(d.liveSnare);
  const hats = p.addTrack("Metallic tops / shuffle").use(d.tops),
    electroTops = p.addTrack("Electro · offbeat hats & perc").use(d.electroTops),
    ride = p.addTrack("Ride · drop drive").use(d.ride),
    shake = p.addTrack("Shaker · sixteenth motion").use(d.shake);
  const tom = p.addTrack("Toms · phrase fills").use(d.tom),
    rockToms = p.addTrack("Rock · acoustic tom fills").use(d.rockToms),
    timpani = p.addTrack("Orchestral · timpani swells").use(d.timpani);
  const roll = p.addTrack("Build · accelerating snare roll").use(d.roll),
    pulse = p.addTrack("Build · kick pulse").use(d.pulse);
  const crash = p.addTrack("Drop / phrase impacts").use(d.impact),
    rockCymbals = p.addTrack("Rock · crash & ride bell").use(d.rockCymbals),
    reverse = p.addTrack("Reverse · phrase pickup").use(d.reverse),
    riser = p.addTrack("Build · tonal riser").use(d.riser);

  const duckHits: number[] = [],
    kickHits: number[] = [];

  return {
    duckHits,
    kickHits,
    write(b: number, root: number) {
      const drop = (b >= 24 && b < 40) || (b >= 72 && b < 88);
      const build = (b >= 8 && b < 24) || (b >= 56 && b < 72);
      const buildPos = b < 24 ? b - 8 : b - 56;
      if (drop) {
        const { kicks, position, second, open, turn, miniTurn } = dropPhrase(b);
        kickHits.push(...kicks.map((t) => b * 4 + t));
        duckHits.push(...kicks.map((t) => b * 4 + t), b * 4 + 2);
        bar(
          kick,
          b,
          kicks.map((t) => note(36, t, 0.08, 1)),
          "Kick · half-time impact",
        );
        bar(
          click,
          b,
          kicks.map((t) => note(60, t, 0.05, 0.92)),
          "Kick · high attack",
        );
        bar(
          electroKick,
          b,
          kicks.map((t, i) => note(i === 0 ? 36 : 35, t, 0.14, i === 0 ? 0.96 : 0.86)),
          "Kick · sampled electro punch",
        );

        const ghosts: Hit[] = miniTurn ? [note(38, 3.5, 0.07, 0.42)] : [];
        bar(snare, b, [note(38, 2, 0.12, 1), ...ghosts], "Snare · main crack / ghost");
        bar(body, b, [note(54, 2, 0.58, 0.95)], "Snare · 185 Hz body");
        bar(tail, b, [note(60, 2.01, 0.38, 0.9)], "Snare · wide noise sustain");
        bar(
          clap,
          b,
          [note(60, 2.006, 0.06, 0.54), note(60, 2.036, 0.08, 0.8), note(60, 2.072, 0.2, 0.6)],
          "Clap · three staggered strikes",
        );
        bar(
          liveSnare,
          b,
          [
            note(38, 2, 0.35, 0.96),
            note(40, 2.004, 0.22, 0.84),
            ...(miniTurn ? [note(37, 1.75, 0.12, 0.55), note(38, 3.75, 0.18, 0.62)] : []),
          ],
          "Snare · acoustic body + rimshot",
        );

        bar(hats, b, dropHats(b), "Metal · open / closed drive");
        if (position >= 2 || second) {
          const offbeats = (turn ? [0.5, 1.5, 2.5] : [0.5, 1.5, 2.5, 3.5]).map((t, i) =>
            note(i === 3 && second ? 46 : 42, t, 0.14, second ? 0.78 : 0.66),
          );
          if (!turn && (second || position >= 4)) {
            offbeats.push(note(37, 1.25, 0.08, 0.52), note(70, 2.75, 0.1, 0.6));
          }
          bar(electroTops, b, offbeats, "Electro · offbeat hats & clave");
        }
        if (second || position >= 4) {
          bar(
            ride,
            b,
            (turn ? [0, 1, 2] : [0, 1, 2, 3]).map((t) => note(89, t + 0.012, 0.4, t % 2 ? 0.56 : 0.7)),
            "Ride · quarter-note lift",
          );
        }
        if (open) {
          bar(
            rockCymbals,
            b,
            (turn ? [0, 1, 2] : [0, 1, 2, 3]).map((t) => note(t === 0 && b % 4 === 0 ? 49 : 53, t, 0.5, 0.76)),
            "Rock · ride bell climax",
          );
        } else if (b % 4 === 0) {
          bar(rockCymbals, b, [note(b % 8 === 0 ? 49 : 57, 0, 1.6, 0.84)], "Rock · crash arrival");
        }
        bar(
          shake,
          b,
          Array.from({ length: turn ? 12 : 16 }, (_, i) =>
            note(60, i * 0.25 + (i % 2 ? 0.02 : 0.004), 0.065, i % 4 === 2 ? 0.68 : i % 2 ? 0.42 : 0.24),
          ),
          "Shaker · layered subdivision",
        );
        if (miniTurn) {
          const times = turn ? [3, 3.25, 3.625] : [3.25, 3.75];
          bar(
            tom,
            b,
            times.map((t, i) => note([50, 47, 42][i]!, t, 0.2, 0.78 + i * 0.06)),
            "Toms · descending turnaround",
          );
          bar(
            rockToms,
            b,
            (turn ? [2.75, 3.0, 3.25, 3.5, 3.75] : [3.25, 3.5, 3.75]).map((t, i) =>
              note([50, 48, 47, 45, 41][i]!, t, 0.22, 0.8 + i * 0.04),
            ),
            "Rock · acoustic turnaround fill",
          );
        }
      } else if (build) {
        const step = buildPos < 8 ? 1 : buildPos < 12 ? 0.5 : buildPos < 15 ? 0.25 : 0.125;
        const end = buildPos === 15 ? 3 : 4;
        bar(
          roll,
          b,
          Array.from({ length: Math.round(end / step) }, (_, i) =>
            note(38, i * step, 0.04, (buildPos < 8 ? 0.34 : 0.45) + buildPos * 0.018 + (i % 4 === 0 ? 0.11 : 0)),
          ),
          "Build · quarter → eighth → sixteenth → thirty-second",
        );
        const pulseStep = buildPos < 12 ? 1 : 0.5;
        bar(
          pulse,
          b,
          Array.from({ length: Math.floor(end / pulseStep) }, (_, i) =>
            note(36, i * pulseStep, 0.06, 0.46 + buildPos * 0.024),
          ),
          "Build · tightening kick pulse",
        );
        if (buildPos >= 8)
          bar(riser, b, [note(66, 0, buildPos === 15 ? 2.9 : 3.96, 0.68)], "Build · rising gated tone");
        if (buildPos < 15) {
          bar(
            hats,
            b,
            [0.5, 1.5, 2.5, 3.5].map((t) => note(42, t, 0.07, 0.42)),
            "Build · offbeat hat",
          );
        }
        if (buildPos >= 12 && buildPos < 15) {
          const timpPitch = Math.max(38, Math.min(50, root + 12));
          bar(
            timpani,
            b,
            [0, 1, 2, 3].map((t, i) => note(timpPitch, t, 0.85, 0.55 + buildPos * 0.02 + i * 0.03)),
            "Timpani · orchestral build roll",
          );
        }
        if (buildPos === 15) {
          bar(tom, b, [note(50, 2.5, 0.16, 0.76), note(42, 2.75, 0.18, 0.9)], "Fill · pre-drop call");
          bar(
            rockToms,
            b,
            [note(50, 2.25, 0.2, 0.78), note(47, 2.5, 0.2, 0.86), note(41, 2.75, 0.2, 0.95)],
            "Rock · pre-drop tom slam",
          );
        }
      } else if (b >= 88 && b < 96) {
        bar(kick, b, [note(36, 0, 0.08, 0.66)], "Reprise · kick pulse");
        bar(snare, b, [note(38, 2, 0.12, 0.54)], "Reprise · distant snare");
        bar(liveSnare, b, [note(37, 2, 0.22, 0.56)], "Reprise · cross-stick");
        bar(
          hats,
          b,
          [0.5, 1.5, 2.5, 3.5].map((t) => note(42, t, 0.06, 0.28)),
          "Reprise · light hats",
        );
      }

      if ([24, 40, 72, 80, 88].includes(b)) {
        bar(timpani, b, [note(42, 0, 2.4, drop ? 0.92 : 0.64)], "Timpani · section impact");
      }
      if ([24, 28, 32, 36, 40, 72, 76, 80, 84, 88, 96].includes(b))
        bar(crash, b, [note(89, 0, 1.7, drop ? 0.88 : 0.42)], "Crash · dry arrival + short space");
      if ([23, 31, 39, 71, 79, 87, 95].includes(b))
        bar(reverse, b, [note(60, build ? 2.08 : 3.08, 0.88, 0.88)], "Reverse · intake");
    },
  };
}
