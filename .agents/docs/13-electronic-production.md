# Electronic synthesis and production

The electronic demo uses native synthesis for electronic parts, recorded soft/grand
piano in quieter sections, and the C ABI drum machine for percussion. The lofi demo is retired. Shared native
and Wasm DSP and silent-test requirements continue to apply.

## Synthesis contract

`oxitone.wavetable@1.0.0` retains its original defaults and parameter indices.
Additive controls provide 16 unison voices per oscillator, twelve eight-frame
wavetable banks (`analog`, `digital`, `vowel`, `pwm`, `fmMetallic`, `hardSync`,
`acidReso`, `growl`, `supersawCluster`, `glassBell`, `organDrawbar`, `foldSine`),
phase warp (`bend`, `asymmetric`, `sync`), B-to-A phase modulation (`fm`) and
ring modulation (`ring`). Bank `pair` retains the original wave/morphTo
interpolation. Position scans adjacent bank frames continuously. Tables are
generated and bandlimited before rendering.
`oxitone.additive@1.0.0` provides an independent 64-partial realtime additive
synthesizer with Nyquist cutoff `< 0.49 * sampleRate`, rolloff, odd/even balance,
harmonic stretch, formant peak/notch, spectral comb, high-harmonic decay,
shimmer, stereo partial spread, mod envelope, and LFO.
`oxitone.noise@1.0.0` provides a dedicated stereo multi-color noise generator
(`white`, `pink`, `brown`, `blue`, `violet`, `crackle`) with sample-and-hold
density, constant-power stereo width (`0` mono to `1` uncorrelated stereo),
deterministic per-note seed, state-variable filter with key tracking and
filter ADSR, LFO (`cutoff`, `level`, `pan`), amp ADSR, and poly/mono/legato glide.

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

Two note-triggered LFOs, amp/filter/modulation envelopes, velocity, key tracking,
deterministic note random and four macros feed eight fixed modulation slots.
Each slot declares source/target/amount/curve. Source IDs and target IDs are
ordered by `packages/protocol/src/authoring/synth-modulation.ts`; sources are bipolar for
LFO/keytrack/random and unipolar for envelopes/velocity/macros. Amount ±1 spans
±24 semitones for pitch, ±48 semitones for cutoff and ±1 for normalized targets.
Targets sum before clamping. Feedback between modulation slots is not allowed.
Curve is a bounded monotonic remap. All storage and indices are fixed before DSP.
An LFO assigned only through the matrix still drives its destinations. Pitch and
cutoff sample the routes every 32 voice frames. Other destinations update at audio
rate, including FM. Reserve bandwidth for enabled FM routes even at a zero crossing.
Restore the normal mip when the last FM or warp control is disabled on a held note.
See [runtime control timing](03-audio-runtime-spec.md) for filter and retrigger behavior.

ADSR curve values −1..1 change segment curvature while preserving exact segment
durations and continuity at retrigger/release. Zero retains the previous linear
envelope. Note-triggered LFO rates use Hz; authoring can derive them from the song
BPM. This version does not claim native MPE, sample resynthesis, arbitrary imported
wavetable banks or full compatibility with commercial synthesizers.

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

_After the Horizon_ runs for 112 bars in F# minor at 150 BPM. `form.ts` defines
the intro (1–8), Build I (9–24), Drop I (25–40), break (41–56), Build II (57–72),
Drop II (73–80), final chorus (81–96), reprise (97–104) and outro (105–112).

- The opening pluck states C#–E–F# in a 3+3+2 grouping. The piano answers
  legato through the damper release. Release A4 before G#4 in bar 2.
  Leave that first exchange exposed. The cello enters in bar 3 and clean guitar
  answers between plucks from bars 5–14, leaving beat three clear. Two staggered
  saw voices rise under bars 9–14 before the wider three-note chords. Build II
  keeps its octave piano and continuous eighth-note guitar instead.
  Each build ends with A resolving to G# over E and clears at least 0.9 beat before the drop.
- In both drops a dedicated 16-voice unison saw plays the three inner notes
  of each chord. A tight three-voice saw centres it and a low-pass envelope
  opens on every attack. Follow the chord strokes, bends and drum ducks.
  Keep this layer out of the builds, bass replies and piano landings.
  In Drop I, the bright saw stack sustains through the answer. The bell moves against
  the high lead. On the fourth bar of a melodic phrase, chord attacks stop before beat three.
  Kept clear of the bassline, the growl pickups answer the hook.
- Land on Dadd9 with the piano in bar 41. Release the octave layer before the
  piano's E, the low fifths before its D and the wide saws after the D. Close
  the saw filter and fade the chord bus over that bar, leaving the hall to ring.
  Fade in a soft triangle and filtered octave saw pad under the piano in bars 41–44.
  Hold A3 and E4 across the change from Dadd9 to Aadd9/C# and release D3 before C#3.
  Leave the pad's tail under the cello entrance in bar 45. The distant kit returns in bar 53 and guitar carries
  the eighth-note pulse into Build II.
- End Build II on the 3+3+2 vocal rhythm, then G#–B and a clear beat.
  In Drop II (73–80), keep the two-bar changes of Drop I and the returning
  hook. Play C#–E–F# on F#m7, F#–E–D on Dadd9, C#–E–A on Aadd9 and
  G#–B–G# on E. Double the lead with the build voice and the lower pulse.
  Give the last eighth of each call and the following bar to the bass.
  Clear both halls and the dotted echo until 0.12 beat after the entrance.
  Bring them back over the first beat. Use a single recorded crash, delay
  the pink noise by 0.14 beat and leave out the white-noise impact.
- Score the kick, chord gates, sub and bass attacks in `score/undertow.ts`.
  Pressure plays F#1, D1, A1 and E1 underneath the four exchanges.
  Hold one sine with a quiet second harmonic through each bar. Duck to
  28% on beat three without resetting the oscillator. Release early under
  the tom fill in bar 76. Raise the sub bus 4.4 dB, keep 4 dB under the first
  F# of the chorus and ease back to unity by bar 85. Trim 1.4 dB before
  the maximizer in Drop II and return to unity over the chorus downbeat.
  On calls, hold Surge behind the melody. On replies, derive its starts
  and durations from the same pulls as Talk. Release over 15 ms. Keep
  five saws an octave up (±11 cents) and one pulse at the root. High-pass
  at 71 Hz and shape the low mids at 178 Hz before a blend of dry signal
  and saturation. Keep the bassline bus mono below 200 Hz.
- Play one talking bass on the kick-keyed rack. Hold one root on each side of
  the snare. Open both formants, the low-pass, the channel fader and Surge
  together. The sine follows its own drum envelope. Pulse twice before and
  twice after the snare in bar 74. Stretch the first pair into a single long
  pull on D in bar 76 and fit three into the same space on A in bar 78.
  Return to the first pair on E and shorten the response to one pulse.
  Release the rack duck in 0.19 beat. Halve the hall at each pickup into
  the bass reply and recover by the next snare. Drop I keeps its square wobble.
- Layer Talk and the supersaw on the same track and kick-keyed bus. Talk uses five
  saws at ±10 cents and a centred square, all at 45% oscillator level.
  Use broad formants (Q 2.1 and 2.65), soft saturation and light phase
  movement. Split dynamics at 345 and 2650 Hz and use soft peak control.
  Place one centred saw and three detuned pairs (±12 cents) one octave
  above Talk. Share its pitch bend, amp envelope and fader curve. The
  same vowel opens the supersaw filter and raises the detuned voices.
  High-pass at 440 Hz. Move a broad mid boost from 1240 to 1880 Hz
  with the upper formant. Restore Talk's two centred saws and narrow
  peaks at bar 81 while silent. Leave the supersaw silent through the
  chorus pickups at bars 84 and 92.
- Finish the last pulse and toms before beat four of bar 80. Bring the cello
  in on E, tie E4 across the return and repeat G#–B into the chorus C#.
  Orbit starts in eighths over E and moves to sixteenths with the shaker in
  bar 82. Add the octave lead, ride and third Halo voice on D in bar 83.
  Release Halo's A5 before G#5 in bars 82 and 85. Keep Orbit clear of G#5,
  the backbeat and high E6.
- The octave lead releases before bar 95. In bar 96, remove the upper saw,
  stop bass and chords before the backbeat and let the final F# echo over
  C#–E–F# glass. Reserve the double crash, sine fall and new saw attack for
  bar 41. In bar 97 piano takes the A–G#–F# answer above a quieter kick.
  Two backbeats yield to two rim clicks and the last kick falls in bar 101.
  Cello stretches that answer across bars 103–106. Guitar picks two notes in
  bar 106 and one in 108. The last F# minor chord rings into a three-second
  export tail. Include two bars of lead-in for the reprise and outro stem checks.

Explicit preparation verifies eight packs. The Yamaha C3 uses five recorded dynamics.
Keep the close pair centred and the Decca pair at 0.14 of the close fader. Send
the piano only to the long hall at 0.43. Audit both microphone channels together
after restoring channel headroom and before the piano EQ. Across 17 roots and five
velocities, require less than 0.1 dB error against the calibration curve and less
than 1 dB RMS loss in mono over 60–700 ms. See `export/piano-audit.ts`.
`modern-edm-kit` provides the kick, layered snare, clap,
hats, ghosts, rim, toms, ride and a crash. Circuit supplies the snare body and roll.
A rock crash and hand percussion complete the kit. Hats share a choke group.
Test that each scored pitch and velocity selects the intended region. Bound sample
registration by the score to keep the Wasm export under 1 GiB. Reserve MIDI channel
10 for drums in the exported copy. Tests use local fixtures and offline sinks.

Kick, snare, tops, fills, hand percussion and the roll feed a common drum group with
no direct master send. The group reaches full level on each drop. Actual kick and
snare onsets drive velocity-weighted ducks of the sub, bassline, chords, lead and hall.
Exclude rise kicks from those envelopes. The kick also keys the growl, Undertow
and sub compressors. Blend in the sub compressor during the drops and shorten its
scored kick dip so the sine recovers under the next note. Keep the sub mono. A
separate maximizer limits each growl bus. Give the Undertow bus a soft clipper,
the keyed compressor and the maximizer only, with no filter or stereo stage, and
duck it from a sixteenth before each backbeat. Soft clip kick, snare and growl locally
and hard clip the drum group. During the drops, blend gain-compensated soft
clipping into the chords and lead before their limiters. Fade these blends and
the sub compressor out before the piano landings. Keep clipping off the master.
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
bus compressor with a high-passed detector. Apply mid/side width, a linked
maximizer and a safety limiter with its ceiling above the maximizer's.

For routine programmatic renders and mastering checks, export a single stereo
master with `renderWav` (`stems: "none"`, the default). Run
`pnpm example:horizon:prepare` after changing the plugin set, then
`pnpm example:horizon`. Check the finished master directly. Keep the separate
diagnostics below optional.

The 48 kHz full render checks duration, tail, section DC and correlation, integrated
loudness within 0.3 LU of −10.3 LUFS and true peak below −1 dBTP. Drop I, Drop II
and the final chorus each require crest above 9 dB and side/mid below −20 dB
after a fourth-order 150 Hz low-pass. Every four-bar phrase in these sections needs
crest above 8.5 dB. Both drops must rise 2–8 dB RMS above the preceding build.
The final chorus may fall at most 1 dB below Drop II. The break sits more
than 5 dB below Drop I and its first phrase 3–14 dB below the preceding four bars.
Require over 12 dB of lift from each gap to the arrival and over 1.5 dB median
150 Hz–6 kHz contrast on the beat-three snare.

For isolated headroom and continuity checks, use `pnpm example:horizon:audit`.
Require non-silent channels at or below −6 dBTP and buses at or below −4.5 dBTP
excluding the master. Both isolated post-fader sub patches must be finite and mono with
a maximum absolute sample step of 0.003 at their scored levels.

For bus balance checks, `pnpm example:horizon:stems` renders seven excerpts.
In Drop II require over −19 dBFS RMS on the sub bus and over −21 dBFS
RMS on the growl rack, measured before the common master send trim.
The intro must retain its acoustic answer, transition bus
and dotted echo alongside the piano, pulse and drums. In the break, measure the pad's
direct contribution 3–10 dB below the piano over bars 41–44 and at least 15 dB
quieter over bars 45–48.

For runtime parity, compare the complete Wasm master PCM against native.
Record process percentiles and allocation counts separately from device callbacks.
See [production notes](../../examples/after-the-horizon/PRODUCTION.md), the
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
