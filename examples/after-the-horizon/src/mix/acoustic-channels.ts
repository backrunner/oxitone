import { effect, type MixerChannel, type Project } from "@oxitone/core";
import type { SongAssets } from "../instruments/acoustic-assets.js";
import { under } from "./gain-staging.js";
import { REGION_HEADROOM_DB, type PianoMicrophones } from "../instruments/piano.js";

/** Fader of the hall pair against the close pair. The hall recordings are 7 dB hotter, so this puts them 1 dB below. */
const HALL = 0.4;

/**
 * Each piano is one performance heard through two pairs of microphones. The close pair carries the
 * hammer and the level of every note. The hall pair is the same strokes about five metres away:
 * the room of the recording, wide and a few milliseconds late.
 */
export function createAcousticChannels(p: Project, assets: SongAssets, keysBus: MixerChannel, orchBus: MixerChannel) {
  const microphones = (name: string, piano: PianoMicrophones, level: number) => [
    p.addChannel({
      name: `${name} · close pair`,
      instrument: piano.close,
      mixerChannelId: keysBus.id,
      level,
      // Over the strings each key sits at its own place between the two microphones, up to 12 dB
      // to one side. At a third of its width, summed with the hall pair, A4 leans 6 dB to the left
      // and every other note of the melody stays within 2 dB of the centre.
      effectChain: [effect("utility", { width: 0.35, gainDb: REGION_HEADROOM_DB })],
    }),
    p.addChannel({
      name: `${name} · hall pair`,
      instrument: piano.hall,
      mixerChannelId: keysBus.id,
      level: level * HALL,
      // The hall microphones also record the rumble of the room. The bass comes from the close pair.
      // Close behind the close pair, the hall pair is most of the piano's width and room.
      effectChain: [
        effect("utility", { gainDb: REGION_HEADROOM_DB }),
        effect("filter", { mode: 1, cutoffHz: 160, resonance: 0.707 }),
      ],
    }),
  ];
  const keys = microphones("Soft Piano", assets.pianos.soft, 2 * under("piano"));
  const grand = microphones("Grand Piano", assets.pianos.grand, 2 * under("piano"));
  const guitar = p.addChannel({
    name: "Clean Guitar · picking",
    instrument: assets.guitar,
    mixerChannelId: orchBus.id,
    level: 0.42,
    pan: 0.18,
    effectChain: [effect("filter", { mode: 1, cutoffHz: 140, resonance: 0.707 })],
  });
  const violins = p.addChannel({
    name: "Violin Section · upper line",
    instrument: assets.violins,
    mixerChannelId: orchBus.id,
    level: 0.49,
    pan: -0.12,
  });
  const cellos = p.addChannel({
    name: "Cello Section · lower line",
    instrument: assets.cellos,
    mixerChannelId: orchBus.id,
    level: 0.67,
    pan: 0.11,
  });
  return { keys, grand, guitar, violins, cellos };
}
