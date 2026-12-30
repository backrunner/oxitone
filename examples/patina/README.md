# Velvet Attic · Patina

An eight-bar lo-fi soul groove at 88 BPM rendered exclusively through standalone `.oxp` plugins (`loadBuiltins: false`). Every channel and the master bus showcase a different factory preset of **`oxitone.patina@1.0.0`**, Oxitone's six-stage vintage coloration and texture processor:

- **Felt Keys** (`velvet-felt`) — iron-core transformer low bloom, dark felt damping, slow turntable wow and envelope-followed vinyl dust on an electric piano voicing.
- **Triode Bass** (`warm-tube`) — 2× oversampled asymmetric dual-triode saturation with even-order harmonic weight and centered sub-bass (`monoLowHz: 120`).
- **12-Bit Kit** (`sp-crunch`) — companded R-2R vintage sampler quantization (`11 bits` at `26.04 kHz` with clock jitter) into a solid-state transistor preamp.
- **Tube Radio** (`tube-radio`) — 1950s tabletop AM tube radio contour (`width: 0` mono) with atmospheric radio static.
- **Arcade Fill** (`arcade-crush`) — hard `6.5-bit` / `11.025 kHz` stepped turnaround fills at the ends of bars 4 and 8.
- **Master Bus** (`dusty-vinyl` master trim) — subtle 33 RPM platter motion, gentle triode glue and surface patina running 100% wet through Patina's internal stage blends without parallel dry/wet comb filtering.

From a checkout with the workspace packages, CLI and native binding built, run:

```sh
pnpm example:patina
pnpm daw examples/patina
```

The first command builds `oxitone.patina.oxp`, `oxitone.additive.oxp` and `example.drums.oxp` into `examples/patina/target/` and renders `target/velvet-attic.wav` offline without opening an audio device. The second opens the project in the native DAW with Patina's three-page GPUI panel (**Color**, **Tone**, **Motion**).

**Color** pairs saturation with digital processing. **Tone** combines the medium profile and filters with stereo and output controls. **Motion** holds pitch drift and surface texture. A × label indicates a multiplier. Set **Width ×** to 1 for the original stereo width, or 0 to collapse it to mono.

## Signal chain & parameters

Patina processes stereo audio through six stages with constant prepare-time PDC latency (`48 + round(0.005 × sampleRate)` frames; `288` frames / `6.0 ms` at `48 kHz`):

| Stage                  | Parameters                                                                  | Behavior                                                                                                                                                                                  |
| ---------------------- | --------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Pitch Drift & Wear** | `wow`, `flutter`, `driftRate`, `dropout`                                    | Passive 3rd-order Lagrange (`f64`) fractional delay modulation plus deterministic magnetic oxide dropouts that muffle highs before dipping midband level.                                 |
| **Analog Saturation**  | `driveMode`, `driveDb`, `driveBias`, `driveColor`, `driveMix`               | 97-tap Kaiser half-band 2× oversampled circuits (`0` Tube, `1` Tape, `2` Transistor, `3` Transformer) blended against a phase-aligned 48-frame dry path.                                  |
| **Digital & Sampler**  | `digitalMode`, `bits`, `rateHz`, `jitter`, `digitalMix`                     | Sample-and-hold decimation (`400–48000 Hz`), deterministic clock jitter, and continuous `2–24` bit quantization (`0` Vintage DAC, `1` Hard Crush, `2` Wavefold).                          |
| **Medium & Cabinet**   | `timbreProfile`, `timbreAmount`, `lowCutHz`, `highCutHz`, `timbreResonance` | Seven acoustic medium contours (`0` Flat, `1` Vinyl, `2` Cassette, `3` Tube Radio, `4` Telephone, `5` Small Speaker, `6` Dark Felt) plus resonant HP/LP cuts.                             |
| **Surface Texture**    | `noiseType`, `noiseLevel`, `noiseFollow`, `noiseTone`                       | Procedural stereo textures (`0` Vinyl, `1` Tape Hiss, `2` Tube Hum, `3` Radio Static). At `noiseFollow: 1`, texture rides the input envelope and decays to exact digital zero in silence. |
| **Stereo & Master**    | `inputDb`, `monoLowHz`, `width`, `outputDb`                                 | Input trim, sub-bass mono centering (`20–600 Hz`), M/S stereo width (`0–2`, `0` = mono), and output gain with headroom protection.                                                        |

## Factory presets

Read presets programmatically via `openOxp` and `readOxpPreset` from `oxitone/oxp`, or select them directly in the DAW:

| Category                  | Preset IDs                                                             |
| ------------------------- | ---------------------------------------------------------------------- |
| Analog & Mastering        | `warm-tube`, `iron-console`, `reel-master`                             |
| Vinyl & Tape Media        | `dusty-vinyl`, `worn-cassette`, `velvet-felt`, `broken-deck`           |
| Vintage Samplers & Glitch | `sp-crunch`, `arcade-crush`, `folded-glitch`                           |
| Speakers & Transmissions  | `tube-radio`, `late-night-phone`, `boombox-speaker`, `shortwave-ghost` |
