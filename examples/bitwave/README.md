# Star Hop · Bitwave

A twelve-bar chiptune at 156 BPM. All nine tracks use the same standalone `oxitone.bitwave@1.0.0` instrument. The opening leaves the pulse melody, triangle bass and glass keys exposed. The beat enters in bar two. Listen for the narrow pulse answering the lead and the rising effect at the ends of bars four and eight.

From a checkout with the workspace packages, CLI and native binding built, run

```sh
pnpm example:bitwave
pnpm daw examples/bitwave
```

The first command builds the host architecture's `target/oxitone.bitwave.oxp` inside this example. The second opens the clean project in the DAW. Its `oxitone.json` allows the locally built native plugin and disables global discovery and built-ins. Use the local development policy only for trusted native code.

### Compare the same performance

[audition.ts](audition.ts) renders three versions of Star Hop as 48 kHz float WAVs offline. Each pass uses the same notes, instrument patches and channel mix. Only the Color settings and a constant master gain change. The script measures each version, adjusts its gain to −17 LUFS and checks that its true peak stays below −1 dBTP.

| File under `target/`    | Settings applied to each instrument   |
| ----------------------- | ------------------------------------- |
| `star-hop.wav`          | Both stages bypassed                  |
| `star-hop-analog.wav`   | 90% Warmth, 11 dB drive, 4.2 kHz tone |
| `star-hop-bitcrush.wav` | 72% Crush, 4 bits, 8.4 kHz hold clock |

For isolated sounds, play `target/color-patches.wav`. Each instrument gets two bars at 120 BPM. Velvet Lead starts at 0 seconds, Ember Bass at 4, Pixel Keys at 8 and Grit Arp at 12.

## Playing Bitwave

Start with `instrumentPlugin("oxitone.bitwave")` for Beacon Lead. On **Chip**, balance the two pulses, stepped triangle and noise. **Motion** controls the note envelope, pitch sweep, arpeggio and vibrato. **Color** runs analog saturation into a bitcrusher. Both effects default to bypass. The design takes inspiration from console chips and adds eight voices, independent envelopes and stereo spread.

| Parameters                              | Behavior                                                                                                                                                                   |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pulseA`, `pulseB`, `triangle`, `noise` | Independent 0–1 levels. Set unused sources to zero for a solo oscillator.                                                                                                  |
| `dutyA`, `dutyB`                        | 0–3 select 12.5%, 25%, 50% and 75%. Narrower pulses give a thinner, brighter lead.                                                                                         |
| `interval`, `octave`                    | B tuning in semitones (−24 to +24). Triangle octave values 0, 1, 2 select down, unison and up.                                                                             |
| `noiseMode`, `noiseHz`, `noiseDecay`    | Mode 0 gives long noise, 1 a metallic loop. The clock runs at 80–24000 Hz. Fade in seconds, with 0 following the main envelope.                                            |
| `attack`, `decay`, `sustain`, `release` | Times in seconds and sustain level 0–1, captured at note-on. Use zero sustain for percussion.                                                                              |
| `sweep`, `sweepTime`                    | Starting pitch offset in semitones and time in seconds to return to the played note. A positive offset makes a descending kick.                                            |
| `vibrato`, `vibratoRate`, `clock`       | Depth in semitones and speed in Hz. Vibrato fades in on held notes. Clock 0 updates pitch modulation every sample, 1 steps it at 60 Hz.                                    |
| `arp`, `arpRate`                        | 0–5 select off, octave, major, minor, sus4 or stacked fifths. Set steps per second to BPM × steps per beat / 60.                                                           |
| `width`, `volume`                       | Stereo spread of the pulse pair and overall level, both 0–1. Set width to 0 for mono.                                                                                      |
| `warmth`, `driveDb`, `toneHz`           | Mix in 0–1 of the analog path. Drive adds soft saturation at 0–18 dB. Lower the 600–20000 Hz cutoff for softer edges.                                                      |
| `crush`, `bits`, `crushHz`              | Mix in 0–1 of the reduced signal. Depth is 3–12 bits. Lower the stereo hold clock from 48000 toward 1000 Hz for stronger aliasing. It tops out at the project sample rate. |

The instrument synthesizes at 4× and reports 36 frames of latency for host compensation. The analog model is a creative saturation and filtering stage. For a clear melody above a low hold rate, blend some of the dry sound back in.

In the **Chip** mixer, **Output** sets the overall instrument level. The two pulse duty controls sit together. On a narrow **Motion** page, switch between **Amplifier** and **Pitch motion** above the controls. Widen the window to see the envelope beside the pitch tools.

## Factory sounds

The package contains complete parameter sets. [song.ts](src/song.ts) reads them through `resolveProjectOxp`, `openOxp` and `readOxpPreset` from `oxitone/oxp`. Change a patch ID or spread its parameters and override individual values as in the Orbit track.

| Part               | Preset IDs                                     |
| ------------------ | ---------------------------------------------- |
| Lead               | `beacon`, `pin`, `twins`                       |
| Bass               | `deep`, `drive`                                |
| Keys and arpeggios | `glass`, `orbit`                               |
| Effects            | `signal`, `zap`                                |
| Analog             | `velvet` (lead), `ember` (bass)                |
| Bitcrush           | `pixel` (keys), `grit` (arp with both stages)  |
| Percussion         | `kick` (try MIDI 36), `snare` (52), `hat` (84) |

Each percussion patch plays across the keyboard. Give the kick about 250 ms before note-off to hear its full pitch fall and decay.
