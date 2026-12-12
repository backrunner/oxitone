import { effect, type MixerChannel, type Project } from "@oxitone/core";
import type { SongAssets } from "../instruments/acoustic-assets.js";
import { under } from "./gain-staging.js";
import { REGION_HEADROOM_DB, type PianoMicrophones } from "../instruments/piano.js";

/** The louder, delayed Decca pair supplies room around a direct, centred attack. */
const HALL = 0.14;

/**
 * Each piano is one performance heard through two pairs of microphones. The close pair carries the
 * hammer and the level of every note. The hall pair is the same strokes about five metres away:
 * the room of the recording, wide and a few milliseconds late.
 */
export function pianoChannels(p: Project, keysBus: MixerChannel, name: string, piano: PianoMicrophones) {
  const level = 2 * under("piano");
  return [
    p.addChannel({
      name: `${name} · close pair`,
      instrument: piano.close,
      mixerChannelId: keysBus.id,
      level,
      // Large left/right level differences over the strings would otherwise move the melody on each key.
      effectChain: [effect("utility", { width: 0.12, gainDb: REGION_HEADROOM_DB })],
    }),
    p.addChannel({
      name: `${name} · hall pair`,
      instrument: piano.hall,
      mixerChannelId: keysBus.id,
      level: level * HALL,
      // The hall microphones also record the rumble of the room. The bass comes from the close pair.
      effectChain: [
        effect("utility", { width: 0.7, gainDb: REGION_HEADROOM_DB }),
        effect("filter", { mode: 1, cutoffHz: 160, resonance: 0.707 }),
      ],
    }),
  ];
}

export function createAcousticChannels(p: Project, assets: SongAssets, keysBus: MixerChannel, orchBus: MixerChannel) {
  const keys = pianoChannels(p, keysBus, "Soft Piano", assets.pianos.soft);
  const grand = pianoChannels(p, keysBus, "Grand Piano", assets.pianos.grand);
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
