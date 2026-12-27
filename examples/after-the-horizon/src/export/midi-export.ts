import type { ProjectSnapshot } from "@oxitone/protocol";

/** MIDI-only copy: retain unrestricted authoring/audio tracks and group drum exports on GM 10. */
export function midiSnapshot(source: ProjectSnapshot): ProjectSnapshot {
  const copy = structuredClone(source);
  // Explicit demo timbre families; shared MIDI channels cannot reproduce independent patches/CCs.
  const families: [RegExp, number][] = [
    [/^Soft Piano/, 1],
    [/^Grand Piano/, 2],
    [/mono sub|^Boom/, 3],
    [/harmonic bassline|^Undertow/, 4],
    [/^Rack · (maw|chainsaw|piston)/, 5],
    [/^Rack · (razor|chip)/, 6],
    [/^Clean Guitar/, 7],
    [/^Cello Section/, 8],
    [/^(Horizon|Flare)/, 9],
    [/^Voice/, 11],
    [/^(Sky|Halo|Body)/, 12],
    [/^Orbit/, 13],
    [/^Violin Section/, 14],
    [/^Inner strings/, 15],
    [/^(Air|Riser|Impact|Swell|Aurora|Mist)/, 16],
  ];
  for (const track of [...copy.tracks].sort((a, b) => a.id.localeCompare(b.id))) {
    const channel = copy.channels.find((c) => c.id === track.channelIds[0]);
    if (!channel) continue;
    if (channel.instrument.pluginId === "example.drums" || channel.instrument.pluginId === "oxitone.drumkit") {
      track.midiChannel = 10;
    } else {
      const family = families.find(([pattern]) => pattern.test(channel.name ?? ""));
      if (!family) throw new Error(`Declare a MIDI export family for ${channel.name ?? channel.id}`);
      track.midiChannel = family[1];
    }
  }
  return copy;
}
