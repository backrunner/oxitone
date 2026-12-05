# Melodic dubstep: multi-engine, orchestral soundpack, and mastering overhaul

The direction is stadium melodic dubstep at 140 BPM in F# minor across a 104-bar form:
intimate pianos, post-rock guitar and harp open the story; cinematic strings and
accelerating percussion drive the builds; a short pre-drop breath clears the air before
two contrasting half-time drops anchored by a 7-layer supersaw/choir/noise chord wall,
a 3-layer hero lead, a 6-layer sub/bass/growl conversation, and a hybrid synthetic +
acoustic drum stack.

Research consulted on 2026-09-08:

| Reference                                                                                                      | Relevant material                                                                                                                                                                                    |
| -------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ghosthack, [Melodic Dubstep Drop from Scratch](https://www.youtube.com/watch?v=T9bK23ezyA8)                    | Chapters: drums/sidechain 2:34, chord stacks 4:42, bell/lead/arp 7:04, sub/growls 9:32, Reese 13:12, vowel 16:31, resampled glitches 18:52                                                           |
| Ghosthack, [From Drop to Track — FL Studio](https://www.youtube.com/watch?v=Cb-sT89x0-U)                       | Develop the second drop half (1:31), lead (15:10), intro/breakdown (23:30/36:00), build (43:18) and full form (53:30)                                                                                |
| Drayen, [Seven Lions / Trivecta / Crystal Skies-style production](https://www.youtube.com/watch?v=nHwhWUuEfVQ) | Build drums 2:21, build layers 2:50, FX 13:09, pre-drop/fills 14:24, percussion 20:06, leads/saws/basses 22:47/26:54/29:26, atmosphere/noise 31:24                                                   |
| Novus, [Epic Melodic Dubstep — FL Studio 21](https://www.youtube.com/watch?v=F-dnLcxXE54)                      | Build 6:17, drop 8:22, lead sound design 9:41, continuation 11:44; visual arrangement shows separate sustained chord stacks and rhythmic bass/fill parts                                             |
| EDMProd, [UK/140 dubstep guide](https://www.edmprod.com/how-to-make-dubstep/)                                  | Written explanation of short kicks, complementary drum layers, sub/mid separation, filtered sends and build subdivisions; its explicitly sparse UK style is a comparison, not the target arrangement |

Scope of access: tutorial descriptions/chapter lists and public storyboard frames
were inspected without playing through a device. Caption requests returned empty;
the linked Ghosthack free FLP archive returned HTTP 503. No claim of having opened
that FLP, watched full videos or auditioned their audio. The written guide was read
in full. The implementation uses independently authored notes and patches; none of
these tutorial assets or commercial presets are embedded or redistributed.

## Multi-engine & mastering architecture (53 tracks / 49 instrument channels)

- **Multi-sampled acoustic & orchestral layers (`oxitone.multisampler`, `@oxitone/soundpacks`)**:
  Soft Piano, independent quiet Piano Ornament, tape/transient-shaped Felt Piano, and
  Grand Piano (Salamander Grand Piano v3, CC BY 3.0) are joined by CC0 Clean Electric
  Guitar post-rock arpeggios, Concert Harp cascades, Violin & Cello sustain sections,
  and Orchestral Timpani swells.
- **7-layer Drop chord stack (`oxitone.wavetable` + `oxitone.additive` + `oxitone.noise`)**:
  Dual-cluster `supersawCluster` wide chords, tight-center `analog` + `pwm` body,
  `pwm` + `glassBell` upper sheen, `hardSync` transient edge, 28-partial vocal-formant
  `additive` choir, rhythmically gated uncorrelated stereo `noise` sustain, and a
  24-partial combed `additive` shimmer halo in the Drop II climax.
- **3-layer Hero Lead & call-and-response (`oxitone.wavetable` + `oxitone.additive`)**:
  Main `Lead · horizon theme` notes are preserved verbatim across both drops and
  reinforced progressively by a 28-partial vocal/reed `additive` body and an octave
  `foldSine` + `glassBell` air double, alongside `Prism` bell replies, `Orbit` 16th
  sparkles, and `Ember` PWM+glass offbeat plucks.
- **Low-end & Cracked Bass arsenal**:
  Pure mono sine Sub (`subBus` with `bassContour`), `foldSine` + `pwm` Harmonic
  Bassline (`lowBus` with `bassEnhancer` + Transformer `warmth`), and five distinct
  sidechained `bassBus` voices (`fmMetallic` Turbine, `growl` + `vowel` Talking Bass,
  `acidReso` + `growl` Neuro turnaround chugs, `hardSync` Laser zaps, and wide
  `analog` + `pwm` Reese) occupying non-overlapping rhythmic pockets, plus 808 Sub
  Impact booms on major arrivals.
- **Hybrid synthetic + multi-sampled percussion (`example.drums`, `oxitone.drumkit`, `oxitone.noise`)**:
  Kick stacks Circuit punch + mono `noise` click + sampled `synth-electro-kit` punch
  into `bassContour`, `transientShaper`, `warmth`, and soft `clipper`. Half-time beat-3
  snare stacks Circuit crack + 190 Hz body + stereo `noise` wire tail + staggered
  chorus claps + velocity-layered `vintage-rock-kit` acoustic snare/rimshot into
  `multibandTransient`, `busCompressor`, and gated convolution room. Real rock toms,
  crashes, ride bells, electro offbeat hats, and blue-noise shakers drive transitions.
- **S-curve pumping, dynamic motion & 8-stage mastering**:
  `music`, `subBus`, `lowBus`, and spatial returns (`hall`, `shimmerVerb`, `echo`)
  follow smooth multi-stage S-curve ducking envelopes with crest bloom on recovery,
  paired with external `kickBus` + `snareBus` sidechain compression on `bassBus` and
  automated turnaround `throws`. Master processing chains 24 Hz subsonic filter,
  `spectralBalancer`, `dynamicEq`, parallel `busCompressor`, Transformer `warmth`,
  3-band `stereoImager` (mono `< 140 Hz`), `maximizer`, and section-staged `limiter`
  at unity master fader so Drop I and Drop II command the peak dynamic arc.
