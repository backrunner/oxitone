import { beatToWire, type ProjectSnapshot } from "@oxitone/protocol";

export function snapshot(gain?: number): ProjectSnapshot {
  return {
    protocolVersion: "1.0",
    revision: "1",
    id: "prj_plugin",
    sampleRate: 48000,
    blockSize: 128,
    seed: 42,
    tempoMap: [{ startBeat: beatToWire(0), bpm: 120 }],
    timeSignatureMap: [{ startBar: 1, numerator: 4, denominator: 4 }],
    markers: [],
    tracks: [{ id: "trk_plugin", channelIds: ["chn_plugin"], patternClipIds: ["pcl_plugin"], sampleClipIds: [] }],
    patterns: [
      {
        id: "pat_plugin",
        lengthBeats: beatToWire(1),
        notes: [{ pitch: 64, start: beatToWire(0), duration: beatToWire(1), velocity: 0.5 }],
      },
    ],
    patternClips: [
      {
        id: "pcl_plugin",
        patternId: "pat_plugin",
        trackId: "trk_plugin",
        startBeat: beatToWire(0),
        durationBeats: beatToWire(1),
      },
    ],
    sampleClips: [],
    samples: [],
    mixerChannels: [],
    automation: [],
    channels: [
      {
        id: "chn_plugin",
        instrument: { pluginId: "oxitone.wavetable", pluginVersion: "1.0.0", parameters: {} },
        effectChain:
          gain === undefined ? [] : [{ pluginId: "fixture.gain", pluginVersion: "1.0.0", parameters: { gain } }],
        level: 0.05,
        pan: 0,
        mixerChannelId: "mix_master",
      },
    ],
  };
}
