# Electronic effects and mastering

The native delay, tape and reverb panels visualize source parameters. The delay chart shows normalized
feedback repeats before filtering. Reverb displays the same low/high decay targets as the tank via
`damping_target`, ahead of the wet filters. Tape displays nominal modulation. See
[the plugin UI contract](11-plugin-ui.md) for the distinction between these diagrams and measured taps.

The processing palette is complete; the electronic demo now uses selected processors
for separate timbre, bus, spatial-return and mastering roles (see 13-electronic-production.md).
All effects use the existing versioned EffectRef, physical parameter values,
normalized automation, host mix/bypass and fixed prepare-time PDC. TypeScript
`effect(kind, parameters, {mix, bypass})` validates the new parameter tables;
`convolver(sampleId, parameters, options)` binds a project impulse SampleRef.

New IDs are `oxitone.nonlinear-filter`, `compactor`, `multiband-dynamics`, `resonator`,
`frequency-shifter`, `pitch-shifter`, `flanger`, `convolver`, `bitcrush`, `tape`,
`spreader`, `limiter`, `transient-shaper`, `maximizer`, `balance`, `de-esser`,
`auto-pan`, `exciter`, `stereo-imager`, `dynamic-eq`, `multiband-transient`,
`spectral-balancer`, `bus-compressor`, `warmth`, `bass-enhancer`, `bass-contour`,
`isolator` (all with the `oxitone.` prefix, version 1.0.0).
All 40 built-in effects (the 27 above plus `eq`, `clipper`, `filter`, `phaser`,
`reverb`, `compressor`, `delay`, `gate`, `chorus`, `saturator`, `utility`,
`distortion`, and `multiband`; legacy `oxitone.limit`
is retired and unified onto `oxitone.limiter`) are exposed in
`packages/protocol/src/authoring/effects.ts` via `effect(kind, parameters, options)`
and listed in the DAW `ProjectPluginCatalog`; cross-boundary tests must keep these in
agreement. Continuous controls are smoothed within DSP, with bounded storage
allocated before processing.

All 40 built-in effects advertise `OXI_INITIAL_PARAMS_IN_CREATE` (`initial_params_in_create: true`)
and accept initial physical parameters through the control-thread creation context (`try_create_v3`,
with compile-time `<name>Beats -> <name>Seconds` conversion at initial BPM on both channel and
mixer-bus inserts). Prepare and reset align internal smoothers to the configured targets on frame 0
without first-block parameter replay, while subsequent runtime automation retains per-control smoothing.
Non-finite input samples are sanitized before oversamplers, feedback loops, and lookahead delay lines.
Utility, Balance, Chorus, Bass Contour, each Stereo Imager band and the shared wet-return stage use the same
double-precision M/S width calculation. Unity width passes the two values through directly.
Near unity, add only the change in the side signal to the left and subtract it from the right.
At narrow widths scale the side signal before adding it back to the mid. Keep the configured
coefficient even within a float32 rounding step of unity. Mono and side folds widen both inputs
before adding or subtracting, including ping-pong injection, flanger and chorus tap averaging.
This preserves representable results throughout the float32 headroom range. A subsequent
gain or widening stage can still exceed that range.
Stereo Imager sums the widened bands independently for each channel before adding the
opposite-polarity decorrelated signal. With all widths at 1 and stereoize off, the LR4
crossover still shifts phase. A loud input on one side must not change the other side.
Bus Compressor applies parallel compression and makeup as one double-precision gain so
zero gain reduction with makeup at 0 dB is transparent at every mix. Warmth retains the
double-precision dry/wet proportion and output gain through the final sum.

Fractional delay taps split integer and fractional offsets before addressing the buffer.
Retain the float64 fractional weight even near whole frames, use linear interpolation below
two frames and third-order Lagrange otherwise, then round the interpolated value to float32.
Predelay crossfades use double-precision weights and end on the new tap.

Biased Distortion, Tape and Warmth use the tanh addition identity to remove the DC bias
without cancelling the small-signal response. The Exciter factors the input out of its
biased Padé curve, keeping the original saturation points and harmonic blend. Three
phase-compensated dry bands, the oversampled returns after DC filtering, band amounts and
output gain are combined in float64, with float32 buffers at the oversampler boundaries.
Tape combines crosstalk and output gain before rounding. A speed change must update
the head-bump filter on the next sample, including after a short block and during a
continuous control ramp. The 32-frame coefficient update interval applies to moving
continuous controls. Final targets take effect when their smoothers settle.
Shared three-band LR4 crossovers (`Crossover3`) use a single `BiquadKind::Allpass` section for mid/high
phase alignment, and harmonic/tape saturation stages (`Distortion`, `Warmth`, `Exciter`, `Bass Enhancer`,
`Tape`) use `f64` DC blockers for sub-Hz precision across 44.1–192 kHz.

- Nonlinear filter: driven 4x zero-delay-feedback OTA state-variable filter solved via
  two-step Newton-Raphson iteration, with normalized bandpass gain across Q
  and low/high/band/notch modes; feedback saturation and resonance are bounded. Constant 72-frame latency.
  With 20 dB of drive on a 7 kHz tone, folded harmonics stay at least 58 dB below the true ones in
  every mode. Warmth meets the same limit at 18 dB of drive in every circuit.
- Compactor: bounded upward compression with separate upward density and fast 1 ms transient
  ballistics, a silence floor and transient emphasis/suppression; it is a density processor,
  not a named commercial clone.
- Multiband Dynamics: stereo-linked three-band upward/downward dynamics with steep LR4 splits
  (`f64` crossover sections and detector ballistics), per-band trims and a global timing scale.
  Depth zero uses the phase-matched crossover sum. This is an original algorithm, not preset or
  code compatibility. Public names, IDs, UI and presets use descriptive Oxitone names; third-party
  product names are not used as aliases or compatibility labels.
- Resonator: four tuned damped modes with harmonic/inharmonic spacing, sample-rate-normalized
  `(48000 / fs).sqrt()` excitation and stereo spread.
- Frequency shifter: analytic-signal quadrature modulation, signed Hz shift;
  frequencies shift additively, with a sample-rate-scaled (`scale = round(fs / 48000).max(1)`)
  `256 * scale + 1`-tap Blackman-windowed Hilbert FIR and `128 * scale`-frame latency
  (257 taps / 128 frames at 48 kHz) preserving low-frequency opposite-sideband rejection at 96/192 kHz.
  Quadrature accuracy degrades near DC/Nyquist; extreme shifts can fold
  content at the band edges. Pitch shifter supports three constant-latency modes
  (`mode`: 0=Pitch semitones/cents, 1=Tune Hz harmonic ratio `sourceHz` → `targetHz`,
  2=Shift Hz latency-aligned additive Hilbert SSB `shiftHz` with rate-scaled Hilbert delay absorbed
  inside the constant window latency); Pitch/Tune Hz use overlapping delay grains to preserve duration
  (with modulation coloration, without claiming formant-preserving vocal or phase-vocoder quality).
  Its 50ms window reports half-window + 8 frames as nominal latency (1208 at
  48kHz) across all modes so automating `mode` never changes PDC. Tape reports 5ms + 48 frames
  (288 at 48kHz); speed modulation also moves the instantaneous read position.
- Flanger: fractional delay sweep, signed feedback and stereo phase offset.
- Convolver: partitioned FFT convolution, stereo or mono IR, 256-frame latency;
  at most 262144 resampled IR frames (cross-rate resampled impulses are gain-normalized by
  `source_sample_rate / sample_rate` to preserve unity convolution gain across sample rates),
  rejecting invalid/empty/oversized impulses before DSP. No resource selects a deterministic
  rate-invariant built-in short room. IR changes rebuild the graph; arbitrary impulse arrays/files
  are never loaded in process.
- Bitcrush: sample-and-hold rate reduction, quantization (`mode`: Round/Fold), pre-crush
  `driveDb`, deterministic `jitter`, and continuous warm-state post-crush reconstruction `lowpassHz`.
  Aliasing/quantization are intentional creative processing, distinct from export dither.
- Tape: 2x oversampled mastering/creative tape coloration (`speed` 15/30 ips, `driveDb`,
  `bias` with post-saturation 10 Hz `f64` DC blocker, pre-saturation `headBumpDb`/`headBumpHz`,
  dynamic `hfComp`, `toneHz` bandwidth, deterministic `wow`/`flutter`, stereo `crosstalk`,
  `outputDb`); no generated hiss, and no claim to measured hardware calibration.
  Latency is 5ms + 48 frames (288 at 48kHz).
- Spreader: high-band bilinear rate-adapted allpass decorrelation, M/S width and protected centered bass.
- Limiter: stereo-linked 4x peak processing (`f64` release ballistics), fixed 5ms lookahead, bounded peak-hold
  gain recovery and reconstruction margin, a gain ramp across the lookahead (the gain never
  steps: two moving averages spanning the lookahead bring every reduction in exactly as its
  peak leaves the delay), external sidechain detector (`sidechainGainDb`,
  `sidechainHighpassHz`), and periodic LFO ducking (`rateBeats`, `rateSeconds`, `lfoDepth`,
  `lfoShape` Pump/Sine/Triangle/Square, `lfoPhase`). When a sidechain route exists, the
  detector reads the 4x-aligned external sidechain only (a silent routed sidechain causes
  zero gain reduction). Verify reconstructed true peaks with the offline meter; oversampling
  is an estimate, not an absolute analog guarantee. Latency is 5ms + 72 frames (312 at 48kHz).
  A 0.985 linear reconstruction reserve (-0.131 dB) sits below the selected ceiling. `oxitone.limiter`
  also serves as the graph's default master protection limiter (`ceilingDb: 0`).

Compressor/Limiter/Gate/Transient Shaper/Dynamic EQ/Bus Compressor must use their own input when no sidechain route exists. A routed
silent detector remains a real external sidechain. Gate adds hysteresis, range, detector filtering
(`sidechainHpHz`, `sidechainLpHz`), `flip` (Gate/Duck), and `listen` (SC audition);
compressor adds detector highpass (`sidechainHighpassHz`) and periodic LFO ducking (`rateBeats`,
`rateSeconds`, `lfoDepth`, `lfoShape`, `lfoPhase`, default `lfoDepth: 0`). Reverb and delay retain existing IDs/defaults,
with reverb wet highpass/lowpass, input-driven ducking and stereo width (the reverb core is the
eight-line feedback delay network of `03-audio-runtime-spec.md`: a mono input returns two
uncorrelated channels at `width: 1`, so `width` above 1 puts the tail out of phase), and delay adding
`stereoOffset`, feedback `saturation`, and quadrature echo modulation (`modRateHz`, `modDepth`). Filter
adds `Notch`/`Allpass` modes (`0..4`) and selectable 12/24 dB/oct `slope` (`0..1`),
with a double-precision topology-preserving state-variable filter per section.

### Motion and wet returns

- `oxitone.filter` and the four bands of `oxitone.eq` share the same two integrator
  states per channel and section. Recompute the response on each moving sample
  and reuse it while stationary. Filter cutoff and Q use 15 and 5 ms time
  constants. EQ frequency and Q use 10 ms, gain uses 20 ms. The first audio
  frame after reset uses the supplied settings. Zero-frame calls set targets only.
  Stationary transfer functions must match the [RBJ reference](https://www.w3.org/TR/audio-eq-cookbook/),
  including the unity-peak bandpass. Compare identical automation in 17 and
  256 frame partitions and check unity DC gain through a moving cascaded low-pass.
- Reverb predelay changes crossfade between two fixed stereo taps for 12 ms.
  During a fade the most recent request waits for the next transition.
  Decay and damping smooth over 5 ms with tank updates every 32 moving samples
  and at settlement. The first frame sets the taps and tank immediately.
- Reverb wet tone and delay feedback use bilinear first-order cuts. Cache
  coefficients while stationary. Blend into high-pass bypass from 21 down to
  20 Hz and low-pass bypass from 19 up to 20 kHz. Delay feedback has an 18 kHz
  maximum and remains filtered. Automating delay time uses a 250 ms double-precision
  glide. A stereo peak follower with 120 ms release feeds a gain smoother
  with a 3 ms time constant, shortened to one fifth of the target echo interval
  for delays below 15 ms. Ducking affects the wet output only.
- These four inserts retain their zero reported latency. Verify with
  `cargo test -p oxitone-mixer --test production mix_motion`.

### Modulation and panels

Chorus adds `voices` (Dual/4-voice Ensemble), signed `feedback`, wet `highpassHz`/`lowpassHz`,
M/S wet `width`, and `reports_tail: true` while keeping existing defaults bit-identical.
All 40 effects have dedicated native panels with parameter-derived response diagrams;
DAW controls submit instance-scoped source transactions. Source/watch, host mix/bypass,
custom panel overrides and system appearance follow 11-plugin-ui.md. Diagrams do not
claim measured signal or effective parameter telemetry.

Additionally, 5 DAW-only passthrough visualizer inserts (`oxitone.spectrum`,
`oxitone.oscilloscope`, `oxitone.vectorscope`, `oxitone.spectrogram`, `oxitone.loudness`)
are registered in the native/Wasm engine at ABI v1 (`PluginKind::Effect`, zero latency,
zero tail) so project graphs compile and run identically everywhere without exposing
builders on `@oxitone/core`'s `effect(...)`. Programmatic/offline execution passes
stereo audio through bit-identically with no tap allocation; live insert capture runs
only when preview telemetry attaches per-insert `AudioTap`s.

### Dynamics, imaging and tone

- Transient Shaper: zero-latency differential multi-envelope attack/sustain shaper (`attackDb`,
  `sustainDb`, `attackMs`, `releaseMs`, `detectorHz`, optional ADAA1 antiderivative soft `clip`, `outputDb`) with
  optional sidechain detector input.
- Maximizer: stereo-linked 4x peak lookahead mastering maximizer (`thresholdDb` pull-down
  push, `ceilingDb`, cubic density `character`, `f64` dual-stage adaptive `releaseMs`, `stereoLink`)
  with fixed 5ms + 72 frames latency (312 at 48kHz) and adaptive `0.985 - 0.11 * character`
  linear reconstruction reserve. It shares the limiter's gain ramp; `character` applies smooth
  post-ramp cubic density shaping (`character: 0` is a plain lookahead limiter).
- Balance: zero-latency insert-stage stereo `balance`, true stereo `pan`, M/S `width`, `gainDb`,
  `channelMode` routing, independent `invertLeft`/`invertRight` polarity, and cascaded 1st-order allpass
  phase alignment (`phaseAmount`, `phaseHz`).
- De-Esser: zero-latency split-band or wideband sibilance suppressor (`frequencyHz`, `q`,
  `thresholdDb`, `maxReductionDb`, `releaseMs`, `mode`, detector `listen`).
- Auto-Pan: zero-latency tempo-synced (`rateBeats` / `rateSeconds`) stereo modulation (`depth`,
  `stereoPhase`, 4 `shape` modes, `bassBypassHz`, `outputDb`).
- Exciter: 3-band LR4 phase-compensated 4x-oversampled even/odd harmonic exciter (`lowHz`,
  `highHz`, `lowDriveDb`/`lowAmount`, `midDriveDb`/`midAmount`, `highDriveDb`/`highAmount`,
  `color`, `lowpassHz`, `outputDb`) with phase-aligned 72-frame dry path.
- Stereo Imager: zero-latency 3-band LR4 phase-compensated M/S width processor (`lowHz`,
  `highHz`, `lowWidth`, `midWidth`, `highWidth`) with mono-compatible mid/high `stereoize`
  decorrelation (`stereoizeMs`, bilinear rate-adapted allpasses, `reports_tail: true`) and `outputDb`.
- Dynamic EQ: zero-latency 4-band shelving/parametric dynamic EQ (`band1..4` `freqHz`/`q`/
  `gainDb`/`dynDb`/`thresholdDb`, shared `attackMs`/`releaseMs`, `outputDb`) with optional
  external sidechain detector (`sidechain_input: true`).
- Multiband Transient: zero-latency 3-band LR4 phase-compensated differential multi-envelope
  attack/sustain shaper (`lowHz`, `highHz`, per-band `AttackDb`/`SustainDb`, `attackMs`,
  `releaseMs`, optional ADAA1 antiderivative soft `clip`, `outputDb`).
- Spectral Balancer: zero-latency 8-band adaptive spectral envelope balancer & resonance
  suppressor (`amount`, `profile` Neutral/Warm/Bright, `mode` Tame peaks/Balance, `crestDb`,
  `speed`, `focusLowHz`, `focusHighHz`, `delta` listen, `outputDb`).
- Bus Compressor: zero-latency mastering/bus compressor (`thresholdDb`, `ratio`, `attackMs`,
  `releaseMs`, dual-stage `autoRelease`, `kneeDb`, `sidechainHpHz`, `stereoLink`,
  `parallelMix`, `makeupDb`) with optional external sidechain detector (`sidechain_input: true`).
- Warmth: 4x-oversampled (72-frame latency) harmonic warmth processor (`character`
  Triode/Transformer/Velvet, `driveDb`, `bodyHz`/`bodyDb`, `silk` high shelf, delayed-dry
  `amount`, `outputDb`).
- Bass Enhancer: 2x-oversampled (48-frame latency) psychoacoustic bass harmonic generator
  (`frequencyHz`, `harmonics`, `driveDb`, `character` even/odd) with mono-coherent Schmitt-hysteresis
  sub-octave reinforcement (`subAmount`), 24 dB/oct `rumbleHz` protection, `dryLow`, and `outputDb`.
- Bass Contour: zero-latency low-end focus & push-pull resonant contour (`crossoverHz`,
  bipolar `punch` Smooth/Punch envelope contrast, `contourHz`, `boostDb`, `cutDb`,
  `monoStrength`, `listenLow`, `outputDb`).
- Isolator: zero-latency 3-band LR4 phase-compensated high/mid/low isolator (`lowHz`,
  `highHz`, `lowGainDb`, `midGainDb`, `highGainDb`, click-free `lowKill`/`midKill`/
  `highKill`, simultaneous 24 dB/oct `highpassHz`/`lowpassHz`, `outputDb`).
  Tests cover transfer/frequency/time
  behavior, tail exhaustion, reset, block independence, PDC and zero allocations.
  Native and Wasm use the same DSP. Automated tests never open output devices.

Verification archive: `benchmarks/results/2026-09-08-effects-production.json`.
At 48kHz/128 frames on Apple M4, individual new-effect default process p99 is at
most 31.042µs; the maximum-length IR case is 443.292µs. These are per-effect
offline timings, with no device/callback/xrun claim. The 16384-frame native/Wasm
comparison includes all 16 typed effects and a non-silent uploaded custom IR;
maximum PCM difference is zero for that fixture, with no process memory growth.

Production direction: layered supersaw chords, short plucks, central sub plus
articulated midbass, harmonic wavetable variations, envelope/automation filter
movement, parallel dynamics and filtered spatial returns. These are general sound
design techniques; no claims of copying Au5/Virtual Riot patches or matching
commercial release quality follow from finite PCM or loudness measurements.
