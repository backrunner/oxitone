import { Project } from "@oxitone/core";
import { defaultSongAssets, type SongAssetFactory } from "./instruments/acoustic-assets.js";
import { writeBreakPad, writeInnerVoices } from "./score/bed.js";
import { writeBuilds } from "./score/build.js";
import { applyBuildMotion } from "./automation/build-motion.js";
import { writeDrops } from "./score/drop.js";
import { writeDropBass } from "./score/drop-bass.js";
import { createDrumArrangement } from "./score/drum-arrangement.js";
import { bpm, form, seams, sectionNames } from "./score/form.js";
import { writeTransitions } from "./score/fx-score.js";
import { createMix } from "./mix/mix.js";
import { applyDrumDistance } from "./automation/drum-motion.js";
import { applyDucking } from "./automation/motion.js";
import { writeOrchestra } from "./score/orchestration.js";
import { writePulse } from "./score/pulse.js";
import { preview } from "./plugin.js";
import { sections } from "./shared.js";
import { applySpace } from "./automation/space-motion.js";
import { writePrism, writeSparkle } from "./score/sparkle.js";
import { applyTimbre } from "./automation/timbre-motion.js";

export const dubstep = {
  slug: "after-the-horizon",
  title: "After the Horizon / 地平线之后",
  bpm,
  bars: form.end,
  sections: sectionNames,
};

/**
 * Read this function top to bottom to follow the project:
 * the mixer first, then each group of parts, then the automation that moves them.
 */
export function createDubstepSong(makeAssets: SongAssetFactory = defaultSongAssets): Project {
  const p = new Project({ name: dubstep.title, seed: 2026120601 });
  p.setTempo(bpm);
  const mix = createMix(p, makeAssets(p));

  writeOrchestra(p, mix);
  const drums = createDrumArrangement(p, mix.percussion);
  writePulse(p.addTrack("Orbit · signature pulse").use(mix.pluck));
  writeInnerVoices(p.addTrack("Inner strings · common tones").use(mix.inner));
  writeBuilds(p, mix, drums);
  writeDrops(p, mix, drums);
  const colors = writeDropBass(p, mix);
  writeSparkle(p, mix);
  writeTransitions(p, mix);
  for (let b = 4; b < form.buildI; b++) drums.intro(b);
  for (const b of seams) drums.land(b);
  for (let b = form.buildII - 4; b < form.buildII; b++) drums.bridge(b);
  for (let b = form.reprise; b < form.reprise + 5; b++) drums.reprise(b);
  writeBreakPad(p.addTrack("Mist · break pad").use(mix.pad));
  writePrism(p.addTrack("Prism · lower hook").use(mix.prism));

  applyDucking(mix, drums);
  applyDrumDistance(mix);
  applySpace(mix);
  applyBuildMotion(mix);
  applyTimbre(mix, colors);
  sections(p, dubstep.sections);
  return p;
}

export default function createProject() {
  return preview(createDubstepSong());
}
