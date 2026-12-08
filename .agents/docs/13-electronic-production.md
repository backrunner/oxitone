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
deterministic per-note seed, multi-mode biquad filter with key tracking and
filter ADSR, LFO (`cutoff`, `level`, `pan`), amp ADSR, and poly/mono/legato glide.

A/B `octave` is an integer −4…4 (default 0), added as 12×octave to the existing
±24-semitone `pitch`. Their independent `level` is 0…1 (default 1), applied to the
audible mix after FM/ring; silent B can still modulate A. Sub is centered, after
the main filter and before amp/velocity, with level 0…1 (default 0), independent
octave −4…4 (default −1) and wave `sine/triangle/saw/square/pulse/rounded` (0…5,
default sine). Pulse is a DC-free 25% duty wave; rounded uses odd 1/n³ partials.
Existing sine Sub preserves its analytic phase path. A/B octave never transposes
Sub. Global pitch modulation/glide affects all three. Frequencies above 0.49 of
the sample rate are suppressed. Mip levels are a third of an octave apart, so the highest
harmonic of any note lies above 0.79 of Nyquist. Filter `resonance` 0 is a Butterworth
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

_After the Horizon_ is a 112-bar F# minor project at 150 BPM with nine sections: intro (bars 1–8), Build I (9–24), Drop I (25–40), break (41–56), Build II (57–72), the bass phrase of Drop II (73–80), final chorus (81–96), reprise (97–104) and outro (105–112). `form.ts` is the single source for these bar numbers. The opening pluck states C#–E–F# in a 3+3+2 eighth-note grouping over F#2 and A3 on soft piano. Piano answers in the following bar. The first kick, hats and snare enter in bars 5, 6 and 7 behind a low-pass that is fully open at bar 13.

Drop I states the eight-bar lead hook and answers it up to C#6. Drop II opens with eight bars in which the lead and voice call in the odd bars and three growl voices answer in the even bars, one voice at a time, with the sub re-articulating on every syllable. The final chorus restates the hook with an octave lead, a sixteenth arpeggio and ride, then changes harmony to D–E–F#m–E while the lead reaches E6. Outside the bass phrase a growl may speak only after the bassline of that bar has ended. Sustained inner voices carry common notes across section boundaries.

The sixteen-bar piano and cello bridge moves through D and A/C# and closes with Bm7–Esus4–E. Cello answers the held piano line and anticipates the A/C# bass in the second half. The guitar keeps its offbeat pulse into Build II, where bridge fragments lead to Bm7 and Esus4–E. Each build is eight bars of groove and eight bars of rise. The roll accelerates from quarters to thirty-seconds, and no note of any track sounds in the last 0.9 beat before a drop. At the reprise the piano calls and the pluck answers. Kit and voice leave in stages.

The Circuit kick anchors beat one and selected pickups. Use its snare on beat three. A high-passed sampled
clap may follow the snare. Hats, ghost strokes and side stick are recordings from the rock kit, which also supplies toms and crash. Spread the hat strokes of a bar over at least two recorded dynamics, keep ghost strokes inside the quietest snare dynamic, and place no ghost stroke or side-stick click on a kick or on the backbeat. A hand-percussion kit supplies tambourine, bongos, congas and maracas. The electro kit supplies the clap layer, ride and a second crash. All hats share a choke group. A soundpack key range registers every sample inside it, and the Wasm build must fit all registered samples and the offline render in 1 GiB, so keep each range to the keys the score plays. Every
scored sample pitch and velocity must select a region with the intended articulation. Reserve MIDI channel 10
for Circuit and sampled drums in the exported copy. Native and Wasm playback retain independent channels.

Kick, snare, tops, fills and percussion send to one drum group and keep `masterSendRatio` at 0. Use actual kick and backbeat onsets for the gain envelopes of sub, bassline, chords, lead and hall, and key the growl bus compressor from the kick bus. Kicks in the eight-bar rise stay out of the envelope list. Scale each dip by the velocity of the hit that causes it.

The kit enters and leaves through five automated values kept in one table in `drum-motion.ts`: a low-pass at the end of the kick, snare, fill and percussion buses, a 12 dB per octave low-pass at the end of the tops bus, the fader of the tops bus, the fader of the drum group and the group's send to the hall. Every low-pass is 20 kHz and the hall send is 0 inside every drop phrase. The low-pass of the tops bus never falls below 2.5 kHz. After Drop I a crash marks bar 41 and the half-time groove continues for four bars with falling velocities. These kicks stay out of the envelope list. The snare leaves after bar 42, the hats after bar 43 and the kick after bar 44.

A second reverb return with a longer decay and no ducking carries the piano, strings, guitar and pluck. The piano sends more to it than any other bus. The chord and lead buses send to it only during the last bar of Drop I and of the final chorus. Both reverb returns close during the empty beat before each drop. The bridge piano holds its left hand for the two bars of each chord and holds a melody note until just before the next one when they are less than a beat apart. Its melody stays inside one recorded dynamic layer.
Keep low bass central and use filtered sends for the snare room, hall and lead echo. Set the amount of `multibandDynamics` with `depth` and leave the insert `mix` at 1: a dry/wet mix sums the input with the phase-shifted crossover output and cancels around the crossover frequencies. The piano uses one set of
recorded attacks per part and a stereo imager on its bus that narrows the bass strings most. The last F# minor piano chord spans bars 111–112 and decays into the export tail. Peaks are held on the buses that make them: the drum group ends in a hard clipper and the chord, lead, bassline and growl buses each end in a limiter. The master ends with a hard clipper driven by 3 dB, a 20 Hz high-pass that removes the DC offset left by clipping, and the maximizer with `character: 0`. Reverb returns keep `width` at 1. The master holds its working level, which includes the center pan law after the limiter.

Explicit preparation verifies seven selected CC0 packs. Both pianos are built from the `steinway-grand` pack and register only the keys and dynamics their scores play: the soft piano the quietest dynamic down to E2, the bridge piano the two quieter dynamics. A piano note may lie at most two semitones from its recorded root.
The score bounds the registered regions. Tests use local fixtures, and real-asset validation runs offline.
See the [demo production notes](../../examples/after-the-horizon/PRODUCTION.md).

The full render verifies duration, section correlation and DC, integrated loudness between −10.5 and −7.5 LUFS,
and true peak below −1 dBTP. Drop I and the bass phrase must each have crest above 6.5 dB, low side/mid below −20 dB after a fourth-order 150 Hz low-pass and section RMS
2–8 dB above the preceding build. The final chorus may sit at most 1 dB below the bass phrase, and the break at least 5 dB below Drop I. The first four bars of the break sit 3–14 dB below the preceding four-bar phrase. Require more than 12 dB between the pre-drop gap and the arrival, and more
than 1.5 dB of median 150 Hz–6 kHz contrast after the beat-three snare. The first and last quarter-seconds of the three-second export tail check that the final chord rings and settles. Intro stems check the piano, pluck and drum group. Mixer stems check the drum group, sub, bassline, inner harmony, saw chords and lead in the first eight bars of Drop I and of the final chorus, and the growl bus and voice in the bass phrase. The break stems include two bars of lead-in and check the balance of piano, acoustic ensemble and sustained harmony in bars 41–48. The Wasm render compares every master
PCM sample against native and records processing percentiles and allocation counts.
The [transition measurements](../../benchmarks/results/2026-12-06-horizon-transitions.json) compare the kit entries and exits, the piano and the top octaves with the preceding master. The [150 BPM rework measurements](../../benchmarks/results/2026-12-06-horizon-energetic.json) compare that master with the 104-bar one before it. The [mix and processing measurements](../../benchmarks/results/2026-12-05-horizon-mix.json), the [arrangement comparison](../../benchmarks/results/2026-12-05-horizon-arrangement.json) and the [whole-song comparison](../../benchmarks/results/2026-12-06-horizon-whole-song.json) document the earlier 140 BPM revisions.

Capability references:

- [Serum 2](https://xferrecords.com/products/serum-2): continuous frame positions,
  FM/phase distortion/ring modulation and oscillator warps.
- [Vital](https://vital.audio/): wavetable warping, modulation remapping, envelopes,
  randomized sources and expressive modulation.
