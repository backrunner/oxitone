# Hosted instrument comparison

On 2026-12-15 the native Oxitone VST3 helper loaded **Vial 1.0.6**. The reference was built locally
for arm64 from [Matt Tytel's public Vital tree](https://github.com/mtytel/vital/tree/636ca0ef517a4db087a6a08a6a8a5e704e21f836),
using the upstream Vial VST3 target with authentication and VST2 replacement disabled.
The [project README](https://github.com/mtytel/vital) explains the public source release schedule.
This measurement applies to that build. It does not establish equivalence with current retail
Vital or Serum. The host inspected the local class, pinned its hash and addressed named normalized
parameters. No vendor preset, bank, sample, plug-in state, source or binary is part of the Oxitone library.

## Reproduce

Build the native SDK, core, VST3 package and release host. Select a trusted local VST3.
The script loads the specified binary via the isolated helper. It checks the class and the expected
control names. Other builds may have different defaults and parameter ranges.

```sh
OXITONE_VITAL_VST3="/absolute/path/to/Vial.vst3" node scripts/vst3/compare-vital.mjs
uv run scripts/vst3/measure-vital.py
```

The [hosted render](../../../scripts/vst3/compare-vital.mjs) creates three separate projects per
test with identical MIDI events, seed 117, 48 kHz stereo, 128 frames, 120 BPM and no channel
inserts. Each file covers eight beats followed by 300 ms of tail. Vial starts from its default
saw and disabled filter. Both stacks use seven voices, nominal ±20 cent limits and linear tuning
spacing. The reference retains its native unison blend. Phase scatter, oscillator implementation and
voice gains differ. The raw files and full parameter records are in `target/examples/vital-ab/`.

The [measurement script](../../../scripts/vst3/measure-vital.py) applies a single constant gain to
each example to reach −22 LUFS integrated, verifies the resulting 24-bit WAVs within 0.01 LU and
checks 4× interpolated peaks. No limiting, dynamic normalization or automatic playback is used.
The reel is `target/examples/Oxitone-Vial-AB.wav`. Each pair plays Vial first and Oxitone second.

| Start | Vial | Oxitone | Score                                   |
| ----- | ---- | ------- | --------------------------------------- |
| Saw   | 0 s  | 4.5 s   | 55, 220, 440 and 1760 Hz                |
| Stack | 9 s  | 13.5 s  | F minor seventh, MIDI 53, 60, 63 and 68 |
| Pluck | 18 s | 22.5 s  | MIDI 60, 67, 70 and 65                  |

## Results

The baseline uses the original 20 kHz primary lowpass, linear stereo spread, evenly spaced
phases and linear amplitude decay. Its three WAVs matched the files captured before the changes
byte for byte. The tuned render bypasses the primary filter, enables wide unison for the chord and
uses the existing decay shape control at −0.34 for the pluck. The decay setting was chosen on
this particular fixture. Other patches may prefer a different curve.

| Measurement                      |      Vial |  Baseline |     Tuned |
| -------------------------------- | --------: | --------: | --------: |
| 55 Hz saw, 16–20 kHz energy      | −33.50 dB | −35.99 dB | −34.08 dB |
| 220 Hz saw, 16–20 kHz energy     | −27.73 dB | −29.66 dB | −27.77 dB |
| 440 Hz saw, 16–20 kHz energy     | −24.77 dB | −26.70 dB | −24.78 dB |
| 1760 Hz saw, 16–20 kHz energy    | −19.34 dB | −21.44 dB | −19.34 dB |
| Chord side-to-mid energy         |  −1.82 dB |  −5.02 dB |  −1.17 dB |
| Pluck envelope RMSE against Vial |         0 |    0.2403 |    0.0456 |

Spectral values are relative to total energy from a Hann window over 100–800 ms of each note.
Stereo width uses the energy ratio of L−R to L+R. Decay compares sixteen 20 ms RMS windows
per note normalized to the first window and averaged across four notes. The largest remaining
spectral difference in this band is on the low A. The tuned stack is slightly wider than the
reference. These are measurements of three dry fixtures. They cannot rank overall sound quality,
aliasing on arbitrary patches or listener preference.

For the exact binary identity, quality gates and stress-test limits see the
[factory audit](../../../benchmarks/results/2026-12-15-factory.json).
