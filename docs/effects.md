# Electronic effects

The engine includes 40 stereo effects. All inserts support `mix` (0..1, default 1),
`bypass`, parameter automation, offline rendering, Wasm and native Preview details.
All 40 built-ins are typed in `effect(kind, parameters?, options?)` and listed in the
DAW plugin catalog.
Rust owns the DSP; code changes update the declarative project through the existing
watch workflow. Rejected builds retain the last valid graph.

```ts
import { Project, effect, createAutomationNamespace } from "oxitone";

const project = new Project();
project.setTempo(140);
const chords = project.addMixerChannel({
  name: "Chords",
  inserts: [
    effect("nonlinearFilter", { cutoffHz: 6500, driveDb: 6, resonance: 0.2 }),
    effect("multibandDynamics", { depth: 0.25, upwardDb: 9 }),
    effect("spreader", { bassMonoHz: 220, amount: 0.3 }),
  ],
});
const automation = createAutomationNamespace();
chords.automate("insert.0.parameter.cutoffHz", automation.sine({ periodBeats: 1, min: 0.35, max: 0.85 }));
project.master.addEffect(effect("limiter", { ceilingDb: -1, releaseMs: 120 }));
```

Helper parameters use physical values (Hz, dB, milliseconds, semitones). Automation
uses normalized values mapped through the descriptor. A filter sweep changes
brightness; use gain envelopes or a sidechain compressor when you also want volume
ducking. Keep the sub on a separate centered path when widening chords or midbass.

| Helper kind          | Controls / use                                                                           |
| -------------------- | ---------------------------------------------------------------------------------------- |
| `nonlinearFilter`    | Driven LP/HP/BP/notch, cutoff, resonance; 2x processing                                  |
| `compactor`          | Bounded upward compression, transient emphasis/suppression                               |
| `multibandDynamics`  | Three LR4 bands, upward/downward dynamics, timing and trims                              |
| `resonator`          | Four tuned modes, decay, brightness, inharmonicity, stereo                               |
| `frequencyShifter`   | Signed additive Hz shift and stereo offset                                               |
| `pitchShifter`       | Pitch (±24 st / ±100 cents), Tune Hz (`sourceHz` → `targetHz`), or Shift Hz (±2000 Hz)   |
| `flanger`            | Fractional delay sweep, signed feedback, stereo phase                                    |
| `convolver`          | Stereo impulse response, predelay, wet high/low cuts                                     |
| `bitcrush`           | Drive, Round/Fold quantization, sample-and-hold rate, jitter & post LPF                  |
| `tape`               | 2x mastering/creative tape (15/30 ips, bias, head bump, HF comp, crosstalk, wow/flutter) |
| `spreader`           | High-band decorrelation, M/S width, bass centering                                       |
| `limiter`            | Stereo-linked 4x lookahead with ramped gain, input gain, ceiling, release, LFO/SC        |
| `compressor`         | Peak/RMS detector, knee, makeup, detector highpass, sidechain/LFO                        |
| `gate`               | Gate/Duck flip, hysteresis, range, detector HP/LP filters & SC listen                    |
| `delay`              | Beat/free echo, ping-pong, stereo offset, feedback saturation, mod & duck                |
| `reverb`             | Dense stereo tail: decay, damping, predelay, wet filtering, ducking and width            |
| `eq`                 | 4-band biquad EQ (low shelf, two parametric peaks, high shelf)                           |
| `filter`             | Multimode biquad (LP/HP/BP/Notch/Allpass), 12/24 dB/oct slope                            |
| `clipper`            | 2x oversampled hard/soft waveshaping clipper                                             |
| `saturator`          | Selectable 2x/4x tanh or cubic soft saturator                                            |
| `distortion`         | 4x soft/hard/fold/asymmetric distortion with bias and tone                               |
| `multiband`          | Complementary broad 3-band upward/downward dynamics                                      |
| `phaser`             | 2x 4/8-stage allpass phaser with feedback                                                |
| `chorus`             | Dual/4-voice Ensemble LFO chorus with feedback, wet HP/LP & stereo width                 |
| `utility`            | Channel gain, M/S width, mono sum, and shared polarity invert                            |
| `transientShaper`    | Independent attack and sustain shaping, detector focus, soft clip                        |
| `maximizer`          | 4x lookahead mastering maximizer with threshold, character, link                         |
| `balance`            | Insert balance, true stereo pan, width, L/R polarity, phase align                        |
| `deEsser`            | Zero-latency split-band or wideband sibilance suppressor                                 |
| `autoPan`            | Beat-synced or free stereo auto-pan / tremolo with bass bypass                           |
| `exciter`            | 3-band LR4 4x even/odd harmonic exciter with aligned dry path                            |
| `stereoImager`       | 3-band LR4 M/S stereo width with mono-compatible stereoize                               |
| `dynamicEq`          | 4-band dynamic shelving/parametric EQ with external sidechain                            |
| `multibandTransient` | 3-band LR4 attack and sustain microdynamics shaper                                       |
| `spectralBalancer`   | 8-band adaptive spectral tilt balancing and resonance taming                             |
| `busCompressor`      | Mastering/bus compressor with auto-release, SC HPF, parallel glue                        |
| `warmth`             | 2x triode/transformer/velvet warmth with body contour & high silk                        |
| `bassEnhancer`       | 2x psychoacoustic bass harmonics, sub-octave weight & rumble cut                         |
| `bassContour`        | Low-end Smooth/Punch focus, push-pull contour & sub mono tighten                         |
| `isolator`           | 3-band LR4 high/mid/low isolator with band kills & 24 dB/oct HP/LP cuts                  |

`oxitone.multiband-dynamics` uses steeper crossovers than the older
`oxitone.multiband`; neither is a third-party product compatibility mode.

Set the amount of `multibandDynamics` with `depth`, not with the insert's `mix`. Its
fourth-order crossover returns a phase-shifted signal, so a `mix` below 1 sums that
with the unshifted input and cancels around both crossover frequencies. On a supersaw
bus with otherwise identical settings, `mix: 0.6` measured 12 dB lower in the 125 Hz
octave, 4 dB lower at 250 Hz and 2 kHz, and 6 dB lower at 4 kHz than `mix` 1. Only
`multibandDynamics` was measured.
The other effects that split with the same crossover (`stereoImager`, `isolator`,
`multibandTransient`, `bassContour`) should be left at `mix` 1 for the same reason.

External impulses use project sample resources:

```ts
import { convolver, importSample } from "oxitone";

const impulse = await importSample("./assets/room.wav");
const sample = project.addSample(impulse);
const room = project.addMixerChannel({
  name: "Room",
  inserts: [convolver(sample.id, { highpassHz: 250, lowpassHz: 8000 })],
});
chords.send(room, { ratio: 0.12 });
```

IRs are decoded, hash-checked, resampled and partitioned before processing. Mono
IRs apply to both channels; stereo IRs process L/R independently. There is no
automatic IR normalization. The limit is 262144 resampled frames (5.46s at 48kHz),
with 256 frames of reported latency. IR changes rebuild the graph. Browser hosts
upload the asset bytes through `WasmEngine.importSample` before compile, as for
sampler resources. `effect("convolver")` uses an included synthesized short room.

Delay pitch movement and grain-based pitch shifting have deliberate coloration;
pitch shifting does not preserve vocal formants. Frequency-shifter quadrature is
less accurate near DC/Nyquist, and large shifts can fold edge frequencies. Tape is
an original coloration model. The mastering limiter includes a 0.9 linear reserve
for reconstruction; verify exported true peaks when setting delivery loudness.

The limiter and the maximizer never step their gain: each reduction is ramped in over the 5 ms
lookahead and arrives with its peak. The maximizer's `character` bends every sample toward the
ceiling and adds harmonics at all levels; set it to 0 for a plain limiter. The soft mode of the
`clipper` also shapes every sample, while the hard mode is linear below its ceiling. To make a
mix loud and keep it clean, hold peaks on the buses that produce them (clip the drum group,
limit detuned stacks and basses) and leave the master a few decibels of work.

The reverb returns two uncorrelated channels from a mono input, with the first reflections on
the side of their source. `width: 1` is its natural width. A `width` above 1 makes the two
channels oppose each other and the tail thins out on a mono speaker.
`mix < 1` or bypass on a limiter blends unrestricted dry audio into the master.

Preparation budgets and algorithms are specified in
[the effects specification](../.agents/docs/14-effects-production.md). Silent DSP
behavior and parity checks verify implementation; release quality still requires
musical balance, sound design and evaluation of the final arrangement/master.
