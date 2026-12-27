import { applyGrowlMotion, type SpokenCut } from "./growl-motion.js";
import { builds, dropPhrases, form } from "../score/form.js";
import type { Mix } from "../mix/mix.js";
import { automation, hz } from "../shared.js";

/** Filter openings, pitch dives, growl syllables and echo throws. */
export function applyTimbre(mix: Mix, cuts: readonly SpokenCut[]) {
  // Orbit opens through each build and is brightest as the final arpeggio.
  const pulseTone: readonly [number, number][] = [
    [0, 1150],
    [4, 1420],
    [8, 1720],
    [16, 2200],
    [23.5, 3300],
    [form.buildII, 1250],
    [form.buildII + 7, 1850],
    [form.dropII - 0.5, 3500],
    [form.finale, 4200],
    [form.reprise - 0.5, 4200],
    [form.reprise, 1260],
    [form.outro, 820],
  ];
  mix.pluck.automate(
    "filter.cutoff",
    automation.polyline(pulseTone.map(([bar, f]) => ({ beat: bar * 4, value: hz(f) }))),
  );

  // The saw stack starts each build closed and reaches its drop setting on the downbeat.
  const cutoff = [{ beat: 0, value: hz(520) }];
  for (const { start, second } of builds) {
    const seam = second ? form.reprise : form.breakdown;
    const beat = start * 4;
    cutoff.push(
      { beat, value: hz(520) },
      { beat: beat + 32, value: hz(800) },
      { beat: beat + 48, value: hz(2400) },
      { beat: beat + 62.5, value: hz(6800) },
      { beat: beat + 64, value: hz(11800) },
      // Keep both answers bright through the end of each drop.
      { beat: seam * 4 - 32, value: hz(13500) },
      { beat: seam * 4, value: hz(13500) },
    );
    // After the last kick, take the edge off the Dadd9 as the piano steps down.
    if (!second) cutoff.push({ beat: seam * 4 + 3.5, value: hz(1550) });
  }
  mix.saw.automate("filter.cutoff", automation.polyline(cutoff));

  // Macro 1 bends the chord layers downward: a short dive on the second stab of the last bar
  // before a full fill. Keep the final Eadd9 in tune as it rings into the piano.
  const dive = [{ beat: 0, value: 0 }];
  for (const { start, kind } of dropPhrases) {
    const last = (start + 7) * 4;
    if (kind === "cutup" || kind === "climax") continue;
    dive.push({ beat: last + 1.8, value: 0 }, { beat: last + 2.45, value: 0.6 });
    // Hold the bend through the release, then reset in the silence.
    dive.push({ beat: last + 3.4, value: 0.6 }, { beat: last + 3.5, value: 0 });
  }
  for (const layer of [mix.saw, mix.core, mix.halo, mix.body]) layer.automate("macro1", automation.polyline(dive));

  applyGrowlMotion(mix, cuts);

  // The echo send opens on the last notes of a phrase and closes before the next one.
  const dry = 0.07,
    wet = 0.4;
  const throws = [{ beat: 0, value: dry }];
  for (const { start, kind } of dropPhrases) {
    if (kind === "cutup") continue;
    for (const bar of [3, 7]) {
      const beat = (start + bar) * 4;
      if (kind === "climax" && bar === 7) {
        // Catch the sustained F# before it releases. One dotted repeat leads into the piano.
        throws.push(
          { beat: beat + 1.45, value: dry },
          { beat: beat + 1.74, value: 0.34 },
          { beat: beat + 2.65, value: 0.34 },
          { beat: beat + 3.1, value: dry },
        );
        continue;
      }
      throws.push(
        { beat: beat + 2.5, value: dry },
        { beat: beat + 2.9, value: wet },
        { beat: beat + 3.9, value: wet },
        { beat: beat + 4, value: dry },
      );
    }
  }
  mix.leadBus.automate(`send.${mix.echo.id}.ratio`, automation.polyline(throws));
}
