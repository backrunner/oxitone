# Electronic synthesis and production

The electronic demo uses native synthesis for electronic parts, recorded soft/grand
piano in quieter sections, and the C ABI drum machine for percussion. The lofi demo is retired. Shared native
and Wasm DSP and silent-test requirements continue to apply.

## Synthesis contract

`oxitone.wavetable@1.0.0` retains its original defaults and parameter indices.
Additive controls provide 16 unison voices per oscillator, 28 eight-frame
wavetable banks (`analog`, `digital`, `vowel`, `pwm`, `fmMetallic`, `hardSync`,
`acidReso`, `growl`, `supersawCluster`, `glassBell`, `organDrawbar`, `foldSine`,
`feltTine`, `reedStack`, `clavWire`, `woodPipe`, `velvetSub`, `hollowTube`, `ironComb`,
`snarl`, `laserSync`, `pinBell`, `nylonPick`, `brassFan`, `silkString`, `airChoir`, `prism`, `bitStair`),
phase warp (`bend`, `asymmetric`, `sync`), B-to-A phase modulation (`fm`) and
ring modulation (`ring`). Bank `pair` retains the original wave/morphTo
interpolation. Position scans adjacent bank frames continuously. Tables are
generated and bandlimited before rendering.

Use `filter.type: "off"` for an unfiltered primary path. This clears the primary integrators
and leaves the second filter, amp envelope and oversampling chain intact. The lowpass default is unchanged.
`performance.wideUnison` defaults to false. When enabled, opposed tuning pairs alternate sides
at the oscillator's spread. Odd counts have a center voice. Phase offsets for stacks are dispersed
deterministically within phaseSpread at note-on. Spread zero centers the voices. Legato retains phase.
Factory package selection happens in the [authoring SDK](04-api-contracts.md). The graph receives
the chosen channel's actual parameters, state and effects.

`oxitone.additive@1.0.0` provides an independent 64-partial realtime additive
synthesizer with Nyquist cutoff `< 0.49 * sampleRate`, rolloff, odd/even balance,
harmonic stretch, formant peak/notch, spectral comb, high-harmonic decay,
shimmer, stereo partial spread, mod envelope, and LFO.
`oxitone.noise@1.0.0` provides a dedicated stereo multi-color noise generator
(`white`, `pink`, `brown`, `blue`, `violet`, `crackle`) with sample-and-hold
density, constant-power stereo width (`0` mono to `1` uncorrelated stereo),
deterministic per-note seed, state-variable filter with key tracking and
filter ADSR, LFO (`cutoff`, `level`, `pan`), amp ADSR, and poly/mono/legato glide.

Noise retains parameter slots 0–27 and advertises transport support. Main filter mode 3
(`off`) clears its integrators and passes the signal through. An independent Butterworth
high-pass precedes it (`filter.lowCutHz` 0…2000, default 0 bypass, 5 ms smoothing).
Use full density, white and both filters bypassed for broadband reference noise.

- `sweep.enabled` defaults to 0 in the descriptor. The TS builder enables it when
  supplied with a sweep object unless explicitly disabled. `sweep.toHz` is 20…20000
  (default 12000). `sweep.beats` is 1/16…64 **quarter notes** (default 4).
  Each voice advances by the current project beat increment divided by this length
  and holds at 1. Disabling pauses progress and removes the sweep. Non-legato triggers
  restart it. Legato keeps progress. Note-off releases the amp normally.
- `sweep.curve` and `sweep.fade` span −1…1, default 0. The shape is
  `u = t / (t + (1 − t) × 2^(3 × curve))`. Interpolate from filter.cutoff to
  toHz in log frequency by u, then add key, envelope, LFO and drift in semitones
  and clamp to 20 Hz…0.45 × sample rate. Gain is `1 − max(fade, 0) + fade × u`
  before output level and pan. The fade also works when the main filter is off.
- `drift.rateHz` 0.01…4 (default 0.25) sets the random cutoff target rate.
  Level and pan run at 1.61× and 0.73×. Three seeded bipolar sequences use cubic
  smoothstep between targets. `drift.cutoff` is 0…48 semitones, `drift.level` and
  `drift.pan` are 0…1. All depths default to zero. They add to the corresponding
  LFO routes, with gain limited to 0…2 and pan to −1…1.

The [noise bank](../../examples/offline/docs/NOISE.md) exercises all 14 presets and the
combined atmosphere and transition demo. The reference presets bypass the filter,
the riser and impact use 16 and 8 beats, and the tape bed rolls off below 45 Hz.
Channel trims on the snare and hat leave headroom for the inserts.

A/B `octave` is an integer −4…4 (default 0), added as 12×octave to the existing
±24-semitone `pitch`. Their independent `level` is 0…1 (default 1), applied to the
audible mix after FM/ring; silent B can still modulate A. Sub is centered, after
the main filter and before amp/velocity, with level 0…1 (default 0), independent
octave −4…4 (default −1) and wave `sine/triangle/saw/square/pulse/rounded` (0…5,
default sine). Pulse is a DC-free 25% duty wave; rounded uses odd 1/n³ partials.
Existing sine Sub preserves its analytic phase path. A/B octave never transposes
Sub. Global pitch modulation/glide affects all three. Frequencies above 0.49 of
the sample rate are suppressed. The mip table uses three levels per octave. The usable bandwidth
depends on pitch and the available integer harmonics. Filter `resonance` 0 is a Butterworth
response (Q 0.707), flat below the cutoff. Bank/warp/FM mip headroom reduces high-frequency
content but is not a guarantee of alias-free audio-rate FM at extreme settings.
Bright cycles played low are read with eight points instead of two, which keeps bass notes free
of table images. The `asymmetric` warp rounds its phase corners at the playing pitch and removes
the offset its skew would add, so it can be driven into saturation or released without a thump.
Named banks and the pulse and rounded subs define all 1024 harmonics a table can hold, so bright
frames keep their own slope up to Nyquist on bass notes. Their level is set by the first 128.

Four note-triggered LFOs, amp/filter/modulation envelopes, velocity, key tracking,
deterministic note random and four macros feed sixteen fixed modulation slots.
Each slot declares source/target/amount/curve. Source IDs and target IDs are
ordered by `packages/protocol/src/authoring/instruments/modulation.ts`; sources are bipolar for
LFO/keytrack/random and unipolar for envelopes/velocity/macros. Amount ±1 spans
±24 semitones for global or individual pitch, ±48 semitones for either cutoff
and ±1 for normalized targets.
Targets sum before clamping. Feedback between modulation slots is not allowed.
Curve is a bounded monotonic remap. All storage and indices are fixed before DSP.
An LFO assigned only through the matrix still drives its destinations. Pitch,
cutoff and resonance sample the routes every 32 internal voice frames (8 during the attack of a
routed envelope) and move to the result in a straight line. Other destinations update at audio
rate, including FM. Reserve bandwidth for enabled FM routes even at a zero crossing.
Restore the normal mip when the last FM or warp control is disabled on a held note.
See [runtime control timing](03-audio-runtime-spec.md) for filter and retrigger behavior.

ADSR curve values −1..1 change segment curvature while preserving exact segment
durations and continuity at retrigger/release. Zero retains the previous linear
envelope. LFO 1 and 2 use Hz. LFO 3 and 4 interpolate 2–16 equally spaced
bipolar points, with smoothstep or linear segments. Each loop has N segments
including the return to point 1. One-shot mode has N−1 segments and holds the
last point. Start on note-on and retrigger on mono, continue in legato. Integrate
the current block BPM (fallback 120) over 1/16–32 beats per pass. The phase is
note-relative. Tempo ramps have block resolution. Project automation is unchanged.

### Oscillator C, filter routing and quality

The first 111 indices stay fixed. C has the same tuning, unison, position,
bank and warp controls as A. Its default level is zero. The A/B crossfade is
independent of C. B still modulates A before audible levels are applied. The
matrix adds C position/warp, individual oscillator pitches and levels, noise
and sub levels, both resonances and cutoff 2. All oscillators follow global
pitch. The main filter takes the mixed signal by default.

Filter 2 is a second independent stereo SVF per voice. Modes are off (default),
serial (first output vs cascade), parallel (filter both copies independently),
and split (first receives A and noise, second receives B and C). Mix is a
linear crossfade from first to second, default 0.5. Filter 2 defaults to low
pass, 1800 Hz and zero resonance. Both filters precede the centered Sub.

Optional `oxitone.wavetable.frames@1` state contains version 1, a mandatory
oversampling factor (1, 2 or 4), and optional arrays of 1–16 cycles per
oscillator. Each frame accepts 32–2048 finite samples in [−1, 1]. Pair mode
scans these frames when present. Other banks override the custom data.
Prepare removes DC, reconstructs each cycle from its Fourier coefficients on
the 2048-point grid, and builds bandlimited mips. Supply a cycle without a
duplicate endpoint. Structural changes recompile the graph. No file decoding,
FFT or table allocation runs during process.

At 2× or 4× the complete voice runs faster internally. The shared half-band
FIR decimates each stereo output before the channel inserts. Host latency is
0/24/36 frames at 1×/2×/4× and the tail includes FIR history. Oversampling
reduces foldback at additional CPU cost. Use the [bank audit](../../examples/offline/docs/GENRE-BANK.md)
for scope, listening examples, limitations and the competitor comparison.

### Hybrid oscillators and performance

The optional `layers` map in version 1 accepts oscA, oscB and oscC. Each entry
can hold a source, spectralWarp or warp2. All structural settings recompile.
The TS builder accepts them directly under the corresponding oscillator.
Each normalized mono PCM buffer holds 256–65536 points in [−1, 1] with an
integer sampleRate of 8000–192000 Hz. The PCM is part of the saved patch.
Do not combine a PCM source with frames or a named bank.

- `source.mode = "extract"` makes 1–16 phase-aligned cycle frames (count
  defaults to 8). Supply rootHz in 20–4000 Hz or let the control thread
  estimate a single stable pitch by normalized autocorrelation. The cycle
  must span at least four points and fit inside the buffer. An ambiguous
  estimate may require an explicit root. Failure returns InvalidProject.
  Cycles are read from the recording with a 48-point windowed sinc.
- `granular` uses two overlapping Hann-windowed grains. Pitch controls read
  speed inside each grain. Each launch aligns to the pitch phase of the
  other head. The recording is stored as exact Fourier truncations of its loop, three
  per octave and at least twice oversampled, and read with a 12-point Kaiser-windowed
  sinc. Playback selects the richest one below Nyquist.
  grainMs defaults to 65 in 5–250 ms.
- `spectral` tracks up to 20 non-harmonic peaks in up to 64 Hann-windowed
  2048-point spectra. Frequency and level come from the exact main lobe of the
  window, also for recordings shorter than it, and its side lobes are not taken
  for partials. Interpolate frequency and amplitude between adjacent
  windows, integrate independent partial phases and fade below Nyquist.
  This is a sinusoidal model. Diffuse noise and residuals are omitted.

Granular and spectral require rootHz below Nyquist. speed −4…4 defaults to 1.
The loop scans independently of pitch. Use 0 for freeze and negative values for
reverse scan. Position offsets the loop, where 0 and 1 coincide. These two modes
use their own readers and do not accept cycle warps. The DSP can combine any
three source types. Phase modulation, equal-power unison placement and gain
operate in the same voice graph.

The pair bank can use `spectralWarp: {stretch, tilt?}` on supplied frames,
extracted cycles or the initial wave/morph pair. Stretch 0.25–4 moves harmonic
h to 1+(h−1)×stretch. Split the complex coefficient between adjacent bins,
apply h^tilt (−1…1, default 0) and discard out-of-range bins. The compiled pair
is fixed until the next graph build. All cycle sources also accept
`warp2: {mode, amount}` with bend, asymmetric or sync and depth 0…1. Apply the
first phase mapping then the second and advance the oscillator exactly once.
Matrix IDs 24–26 are warp2A, warp2B and warp2C. The matrix has 27 targets.

Optional `performance` settings are stored with the patch.

- The embedded Rust instrument accepts routed MIDI 1.0 channel messages in
  isolated/offline graphs. Channel 1 is the lower-zone manager (±2 semitones).
  Members 2–16 have independent pitch bend (bendRange 0–96, default 48
  semitones), channel pressure, per-key pressure and CC74 slide. Member notes
  inherit manager pitch bend and channel pressure. The matrix adds pressure,
  slide and bend at IDs 15–17. Authored score notes use a separate lane.
  Full per-note independence requires poly mode. No RPN zone negotiation,
  device discovery, SysEx interpretation or VST3 Note Expression.
- `keyRatio` (1/128…16) replaces LFO 2 Hz with a multiple of the voice
  frequency capped at 0.49× the internal rate. Audio-rate targets use the
  instantaneous phase. Pitch and filter targets move between control ticks.
  Optional `stereo.left/right` hold 2–32 linear gain knots per side in 0…1,
  indexed by the bipolar LFO 2 value after voice filtering.
- `buses` replaces default grouping with two parallel stereo buses. Each
  sends array holds four gains 0…1 for A, B, C and noise after oscillator
  balance. Each bus offers gain and width 0…2, pan ±1 and soft drive 0…1.
  Keep send weights and controls in double precision. Sum A, B, C and noise
  in that order per channel, then apply width, drive, gain and pan before
  writing float32. Unity width preserves the independent channel sums.
  Split routes each bus to its own filter. Other modes combine the buses.
  The centered Sub continues to bypass the filters.
- `arp` takes up to 32 held keys. order is up, down, bounce, played or root
  (lowest held key), octaves 1–4, stepBeats 1/64…16. Optional steps repeat
  1–64 tuples of semitones ±48, velocity multiplier 0…1 and gate fraction
  0.01…1. Zero velocity or an out-of-range pitch makes a rest. Default step
  uses 0 semitones, 1 velocity and 0.8 gate. Releasing the last key stops
  and resets the pattern. BPM follows the host segment, carrying fractional
  frames across steps. The arpeggiator drives voices and does not rewrite
  authored notes or static MIDI export.
- `insertMacros` is a list of 1–16 mappings from macro 1–4 to a zero-based
  slot (0–63) and continuous physical insert parameter. from and to must
  both be in range. A target may appear once. The embedded graph compiles
  links before processing and writes the mapped value at initialization
  and on macro events. Save these mappings in a channel preset with its rack.
  Slots follow rack order. The standalone C ABI cannot host links.

The [performance example](../../examples/offline/docs/PERFORMANCE.md) exercises
these features with original material. Third-party proprietary preset formats
are outside the product scope.

## Effects and drums

The delay supports ping-pong, feedback highpass and wet ducking,
and advances stereo time smoothing exactly once per sample. A 4x-oversampled
multimode distortion and a stereo-linked three-band upward/downward compressor are built in.
Compression boosts are bounded and gated below the detector floor; no noise gain
from digital silence. Host insert mix/bypass and PDC apply to every effect.
Drum timbre parameters control kick tuning/sweep/click, snare body/snap, hat color,
and per-pad decay. The default kit remains compatible; an electronic preset is
shared by the native and statically linked Wasm drum implementation.

`oxitone.distortion`: mode soft/hard/fold/asymmetric (0…3); driveDb 0…36,
outputDb −36…12, toneHz 200…20000, bias −1…1. Reports 36 frames latency.
`oxitone.multiband`: depth 0…1; bounded upwardDb 0…24, downwardRatio 1…20;
upperThresholdDb −36…0, lowerThresholdDb −60…−24; attackMs 0.1…100,
releaseMs 10…1000; crossovers lowHz 60…500/highHz 1000…8000; three band gainDb
trims ±18 and outputDb −24…12. Complementary residual first-order splits reconstruct
the input at unity gain; these are broad, overlapping bands, not steep linear-phase
crossovers. Upward gain fades out from −60 to −72 dB; digital silence stays zero.
`oxitone.delay` adds pingPong (0/1, default 0), highpassHz 20…2000 (20 bypasses
feedback highpass), ducking 0…1 (default 0). Its time smoother advances once per
stereo frame; this fixes the old channel timing mismatch.
Circuit applies parameter events in the physical ranges advertised by its descriptor.
`kickTune` (32–80 Hz) sets the settled fundamental, `kickSweep` (0–400 Hz) sets the initial pitch excursion and
`snareTune` (100–320 Hz) sets the first membrane mode. The kick has a short attack-noise envelope, the snare
has separate head and wire decays, and metallic hat partials advance at independent frequencies. A closed hat
shortens an active open hat to a five-millisecond fade. Native and Wasm share this DSP and the parameter units.

## Production and acceptance

_After the Horizon_ runs for 120 bars in F# minor at 150 BPM. `form.ts` defines
the intro (1–8), Build I (9–24), Drop I (25–40), break (41–56), Build II (57–72),
Drop II (73–88), final chorus (89–104), reprise (105–112) and outro (113–120).

- The opening pluck states C#–E–F# in a 3+3+2 grouping. The piano answers
  legato through the damper release. Release A4 before G#4 in bar 2.
  Leave that first exchange exposed. The cello enters in bar 3 and clean guitar
  answers between plucks from bars 5–14, leaving beat three clear. Two staggered
  saw voices rise under bars 9–14 before the wider three-note chords. Build II
  keeps its octave piano and continuous eighth-note guitar instead.
  Each build ends with A resolving to G# over E and clears at least 0.9 beat before the drop.
- In the melodic drops a dedicated 16-voice unison saw plays the three inner notes
  of each chord. A tight three-voice saw centres it and a low-pass envelope
  opens on every attack. Follow the chord strokes, bends and drum ducks.
  Keep this layer out of the builds, bass replies and piano landings.
  Score Drop I and the final chorus in two-bar units. The chords hold under the hook
  in the first bar and stop at the backbeat of the second, where the growl rack answers.
  Never overlap an answer with the bassline or a chord.
- Land on Dadd9 with the piano in bar 41. Release the octave layer before the
  piano's E, the low fifths before its D and the wide saws after the D. Close
  the saw filter and fade the chord bus over that bar, leaving the hall to ring.
  Fade in a soft triangle and filtered octave saw pad under the piano in bars 41–44.
  Hold A3 and E4 across the change from Dadd9 to Aadd9/C# and release D3 before C#3.
  Leave the pad's tail under the cello entrance in bar 45. The distant kit returns in bar 53 and guitar carries
  the eighth-note pulse into Build II.
- End Build II on the 3+3+2 vocal rhythm, then G#–B and a clear beat.
  Land both drops on kick, double crash, sub, bass and impact together. Close both
  halls and the dotted echo in the gap. In Drop II keep them closed until 0.12 beat
  after the entrance and bring them back over the first beat.
- Score Drop II as data in `score/cutup.ts`: per bar the kicks, snares, chord stabs and
  bass cuts. A cut names its voice, syllable (`score/gestures.ts`), key, pulses and bend.
  Only one voice sounds at a time and every backbeat keeps a clear sixteenth in front of it.
  Outside stutters, neighbouring cuts never share both voice and syllable. Bars 73–80 and
  85–88 are in half time. Bars 81–84 are four on the floor with snares on two and four.
- Keep the song audible in the cut-up. Its bass figure is the hook's 3+3+2 at double
  speed. The scream sings C#–E–F# and the lead doubles its held notes an octave higher.
  In bars 81–84 the lead chops the hook onto the offbeats of the growls.
  Hold F#m for two bars, D1 for two, F#m again, then A and E.
- Give all rack voices the same three macros, written per cut in
  `automation/growl-motion.ts`: vowel, opening and pitch bend centred at 0.5. Generate
  their 16-frame tables in `instruments/growl-tables.ts`. Place the speaking formants of
  Maw and Razor after the first distortion so drive does not flatten them. High-pass every
  voice above the sub's octave, compress it upward in three bands and soft clip it.
- Hold one mono sine with a quiet second harmonic under the merged span of all cuts and
  stabs, so it does not restart per edit. Add the driven saw bassline an octave above
  under Razor and Chip, which have no low mids.
- Leave shaker, tambourine and hand percussion out of the drops. Duck the stabs of
  Drop II only to 60%, since the edits already leave room for the drums.
- Finish the last cut of bar 88 before beat four and repeat G#–B into the chorus C#.
  Orbit plays sixteenths in the final chorus. Add the octave lead and third Halo voice on
  D in bar 91. Release Halo's A5 before G#5. Keep Orbit clear of G#5, the backbeat and
  high E6.
- The octave lead releases before bar 103. In bar 104, remove the upper saw,
  stop bass and chords before the backbeat and let the final F# echo over
  C#–E–F# glass. Reserve the double crash, sine fall and new saw attack for
  bar 41. In bar 105 piano takes the A–G#–F# answer above a quieter kick.
  Two backbeats yield to two rim clicks and the last kick falls in bar 109.
  Cello stretches that answer across bars 111–114. Guitar picks two notes in
  bar 114 and one in 116. The last F# minor chord rings into a three-second
  export tail. Include two bars of lead-in for the reprise and outro stem checks.

Explicit preparation verifies every soundpack. The Yamaha C3 uses five recorded dynamics.
Keep the close pair centred and the Decca pair at 0.14 of the close fader. Send
the piano only to the long hall at 0.43. Audit both microphone channels together
after restoring channel headroom and before the piano EQ. Across 17 roots and five
velocities, require less than 0.1 dB error against the calibration curve and less
than 1 dB RMS loss in mono over 60–700 ms. See `export/piano-audit.ts`.
`modern-edm-kit` provides the kick, layered snare, clap,
hats, ghosts, rim, toms, ride and a crash. Circuit supplies the snare body and roll.
A rock crash completes the kit. Hats share a choke group.
Test that each scored pitch and velocity selects the intended region. Bound sample
registration by the score to keep the Wasm export under 1 GiB. Reserve MIDI channel
10 for drums in the exported copy. Tests use local fixtures and offline sinks.

Kick, snare, tops, fills, rim click and the roll feed a common drum group with
no direct master send. The group reaches full level on each drop. Actual kick and
snare onsets drive velocity-weighted ducks of the sub, bassline, chords, lead and hall.
Exclude rise kicks from those envelopes. The kick also keys the rack
and sub compressors. Blend in the sub compressor during the drops and shorten its
scored kick dip so the sine recovers under the next note. Keep the sub mono. A
maximizer limits the rack, because the kick would reach the detector of a limiter there.
Give the rack bus an EQ, a soft clipper, the keyed compressor and the maximizer, with no
filter or stereo stage after the clipper. Keep the rack low enough for the snare to clear it
(`SNARE_LIFT_DB`). Soft clip kick, snare and growls locally
and hard clip the drum group. During the drops, blend gain-compensated soft
clipping into the chords and lead before their limiters. Fade these blends and
the sub compressor out before the piano landings. On the master a soft clipper
rounds the shared peaks ahead of the maximizer.
Use `depth` with a fully wet multiband insert to avoid phase
cancellation. Center the low end on its buses. Filter the room and dotted echo.
Open the long hall on the last chord and lead at each landing.
The transition bus combines pitched reverse chords with a band-pass noise sweep,
an accelerating octave rise, a short impact and a descending pink tail. The glass
chord anticipates the opening figure above both build entrances. Automate the
pluck echo and long hall throws. Remove the transition echo before the first
roll and attenuate both hall returns and the dotted echo for each pre-drop gap.

On the master, high-pass at 20 Hz before four-band dynamic EQ. Leave a shallow
280 Hz cut under the piano and let the detector deepen it in the drops. Use
Spectral Balancer in Tame peaks mode above 600 Hz, then a stereo-linked parallel
bus compressor with a high-passed detector. Apply mid/side width and a ride that backs
off 2.5 dB through the second half of each build. Follow with a soft clipper, a linked
maximizer and a safety limiter with its ceiling above the maximizer's.

For routine programmatic renders and mastering checks, export a single stereo
master with `renderWav` (`stems: "none"`, the default). Run
`pnpm example:horizon:prepare` after changing the plugin set, then
`pnpm example:horizon`. Check the finished master directly. Keep the separate
diagnostics below optional.

The 48 kHz full render checks duration, tail, section DC and correlation, integrated
loudness within 0.3 LU of −9.9 LUFS and true peak below −1 dBTP. Drop I, Drop II
and the final chorus each require crest above 9 dB and side/mid below −20 dB
after a fourth-order 150 Hz low-pass. Every four-bar phrase in these sections needs
crest above 8.5 dB. Both drops must rise 2–8 dB RMS above the preceding build.
The final chorus may fall at most 1 dB below Drop II. The break sits more
than 5 dB below Drop I and its first phrase 3–14 dB below the preceding four bars.
Require over 12 dB of lift from each gap to the arrival and over 1.5 dB median
150 Hz–6 kHz contrast on the scored backbeats of each drop.

For isolated headroom and continuity checks, use `pnpm example:horizon:audit`.
Require non-silent channels at or below −6 dBTP and buses at or below −4.5 dBTP
excluding the master. The isolated post-fader sub must be finite and mono with
a maximum absolute sample step of 0.0036 at its scored level.

For bus balance checks, `pnpm example:horizon:stems` renders seven excerpts.
In Drop II require over −21 dBFS RMS on the sub bus and over −19 dBFS
RMS on the growl rack, measured before the common master send trim.
The intro must retain its acoustic answer, transition bus
and dotted echo alongside the piano, pulse and drums. In the break, measure the pad's
direct contribution 3–10 dB below the piano over bars 41–44 and at least 15 dB
quieter over bars 45–48.

For runtime parity, compare the complete Wasm master PCM against native.
Record process percentiles and allocation counts separately from device callbacks.
See [production notes](../../examples/after-the-horizon/PRODUCTION.md), the
[cut-up revision](../../benchmarks/results/2026-12-22-horizon-cutup.json), the
[synth and mix measurements](../../benchmarks/results/2026-12-12-horizon-synth.json),
the [opening and effects comparison](../../benchmarks/results/2026-12-12-horizon-fx.json),
the [earlier bass comparison](../../benchmarks/results/2026-12-13-horizon-undertow.json),
the [melodic revision](../../benchmarks/results/2026-12-13-horizon-drop2.json) and
the [half-time bass arrangement](../../benchmarks/results/2026-12-13-horizon-heavy.json).

Capability references:

- [Serum 2](https://xferrecords.com/products/serum-2): continuous frame positions,
  FM/phase distortion/ring modulation and oscillator warps.
- [Vital](https://vital.audio/): wavetable warping, modulation remapping, envelopes,
  randomized sources and expressive modulation.
