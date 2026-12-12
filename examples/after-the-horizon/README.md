# After the Horizon / 地平线之后

A 112-bar melodic dubstep piece in F# minor at 150 BPM, written entirely as an Oxitone project: 44 tracks, 45 instrument channels and 24 mixer buses. It is the flagship sample project for learning the SDK. Every part of a production of this kind lives in its own functional directory, from the chord table to the master chain.

A plucked synth states C#–E–F# over a low piano F# and A, and the piano answers in the next bar. Cello joins in bar 3 and the guitar picks between the plucks from bar 5. A reversed glass chord anticipates the first build, where two quiet saw voices open beneath the piano. Two sixteen-bar builds lead to two drops. Drop I states the eight-bar hook and answers it a third higher. It lands with both crashes and the piano on Dadd9. Drop II opens with eight bars in which the lead and three growl basses trade bars, then plays a sixteen-bar final chorus with an octave lead, an arpeggio and a ride. The stack cuts off at the last backbeat. The piano answers the lead over a quiet kick, cello carries its answer into the outro and guitar replies twice before the final F# minor chord. The export runs 182.20 seconds including the tail.

## Render and inspect

Run these commands from the repository root.

```sh
pnpm build
pnpm example:horizon:prepare
pnpm example:horizon
pnpm example:horizon:stems
pnpm example:horizon:audit
pnpm build:wasm
pnpm example:horizon:wasm
```

Preparation builds and hash-pins all 26 standalone `.oxp` plugins used by the song (the Circuit drum synth with its bundled declarative UI plus every first-party `oxitone.*` instrument and effect) into `target/examples/after-the-horizon/plugins/` and `oxp-manifest.json`, and prepares eight soundpacks: the two microphone pairs of the piano under CC BY 4.0, five under CC0 and the EDM drum kit under the Unlicense. Both `render` and `stems` execute on a pure-`.oxp` decoupled engine (`loadBuiltins: false`), verifying `format === "oxp"` on every plugin and zero faults. The score limits the registered key range for each instrument, and the registered dynamics for the piano. Tests use local fixtures. The render commands write files offline.

The full master, MIDI, snapshot, credits and section report are in `target/examples/after-the-horizon/`. `intro-stems/` checks the opening piano, pulse, acoustic answer, drum group, transitions and echo. `drop-stems/`, `drop-ii-stems/` and `final-stems/` contain the first eight bars of Drop I, of the bass phrase and of the final chorus. `break-stems/`, `reprise-stems/` and `outro-stems/` include two bars of lead-in so the sustained voices cross the section boundaries. Each `report.json` maps filenames to buses. The Wasm comparison is in `target/examples/wasm/report.json`.

The optional full-song audit writes `mix-audit/report.json`. It measures all 45 instrument channels after their faders, all 23 mix buses and the master in three offline passes. It checks headroom, silence and continuity of the isolated sine sub. A separate pass plays 85 piano notes through both microphone channels and checks the level curve and mono compatibility. See `piano-audit/report.json` for each note. Allow several minutes for these passes.

To measure one passage with a spectrogram and one WAV per bus, run the following command.

```sh
oxitone inspect examples/after-the-horizon target/inspect --bars 73..77 --audio
```

## Open in DAW / preview

```sh
pnpm build:preview
pnpm example:horizon:prepare
pnpm install:cli
oxitone daw examples/after-the-horizon
oxitone preview examples/after-the-horizon
oxitone build examples/after-the-horizon -o target/examples/after-the-horizon.mjs
oxitone preview target/examples/after-the-horizon.mjs
```

`oxitone.json` declares `src/song.ts` as the project entry, enrolls `src/` as editable DAW source, and excludes `src/export/` so offline render scripts stay separate while `package.json`, assets, and save journals resolve at the project root. Direct entry paths such as `oxitone daw examples/after-the-horizon/src/song.ts` resolve the same manifest automatically.

## Where to read

Start with `src/song.ts`. It creates the mixer, calls one function per group of parts and then applies the automation.

| To learn                                    | Read                                                                                                                       | What it shows                                                                                                                                                                                     |
| ------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Planning a song as data                     | `src/score/form.ts`, `src/score/harmony.ts`, `src/score/themes.ts`                                                         | Tempo and section map, the phrase plan of each drop, one voicing table for every part, and each eight-bar lead line as a list of notes                                                            |
| Wavetable, additive and noise sound design  | `src/instruments/synth-patches.ts`, `src/instruments/bass-patches.ts`, `src/instruments/fx-patches.ts`                     | Supersaw stacks, a legato lead with glide, a formant voice, three growl basses, risers, impacts and a falling sine                                                                                |
| Layering one score over several instruments | `src/mix/drum-mix.ts`, `src/score/drum-arrangement.ts`, `src/score/drop.ts`                                                | A track that drives two kick layers, a four-layer backbeat, and chords spread over three saw layers                                                                                               |
| Drum writing                                | `src/score/phrasing.ts`, `src/score/percussion-score.ts`, `src/score/drum-fills.ts`, `src/score/drum-arrangement.ts`       | Half-time groove, kick variations per bar, hats spread over two closed samples, ghost strokes, rim click, tambourine and hand drums, fills at phrase ends, an accelerating build roll             |
| Bass writing                                | `src/score/drop-bass.ts`                                                                                                   | Bass syllables as `[voice, start, length, pitch, colour]`, a sub that follows them, and timbre changes returned for automation                                                                    |
| Buses, sends and sidechain                  | `src/mix/drum-buses.ts`, `src/mix/buses.ts`, `src/mix/master-chain.ts`                                                     | A drum group bus, filtered reverb and delay returns, a compressor keyed from the kick, mono low end, group compressors and peak control on the buses                                              |
| Gain staging and mastering                  | `src/mix/gain-staging.ts`, `src/mix/master-chain.ts`                                                                       | Input trims that keep every meter under full scale, fader factors for the unity-centre stereo balance, glue compression, and a maximizer fitted to −10.3 LUFS with a limiter behind it            |
| Automation                                  | `src/automation/motion.ts`, `src/automation/timbre-motion.ts`, `src/automation/build-motion.ts`                            | Ducking envelopes built from the drum onsets, filter openings, macro pitch dives, step automation per bass note, echo throws, riser curves                                                        |
| Entering and leaving                        | `src/automation/drum-motion.ts`, `src/automation/space-motion.ts`                                                          | A kit that opens through a low-pass, fader and reverb send, a drop that lands on one hit sent to the hall, reverb throws on the last chord of a drop, returns that close before a drop            |
| Builds and transitions                      | `src/score/first-light.ts`, `src/score/build.ts`, `src/score/fx-score.ts`                                                  | Tied chords with a resolving suspension, vocal calls, reverse swells, impacts and the empty beat before each drop                                                                                 |
| Recorded instruments                        | `src/instruments/acoustic-assets.ts`, `src/instruments/piano.ts`, `src/score/piano-score.ts`, `src/score/orchestration.ts` | Hash-pinned soundpacks, a piano limited to the keys and dynamics it plays, a sustain pedal written into note lengths, a bridge melody on the eighth-note grid, and strings that carry transitions |
| Offline verification                        | `src/export/render.ts`, `src/export/stems.ts`, `src/export/verify.ts`, `src/export/impact-analysis.ts`                     | Loudness, true peak, section levels, the pre-drop gap and the snare measured from the rendered PCM                                                                                                |

To change the song, edit the chorus in `src/score/themes.ts` and `src/score/harmony.ts`, the bass sentences in `src/score/drop-bass.ts`, the opening pulse in `src/score/pulse.ts`, the piano bookends in `src/score/piano-bookends.ts` and the bridge in `src/score/piano-score.ts`. MIDI export groups percussion on channel 10 and assigns pitched tracks to timbre families in `src/export/midi-export.ts`.

Both pianos play the Headroom Piano by Bengt Nilsson, a Yamaha C3 recorded by a close pair and a hall pair at once. Each piano track drives one channel per pair and plays all five recorded dynamics. `src/instruments/piano-levels.ts` trims every recorded root and `src/instruments/piano-tuning.ts` tunes each one to A = 440 Hz. The piano is licensed under CC BY 4.0, so a published render must credit it as `CREDITS.txt` does. Guitar, strings, the crash and the hand percussion are CC0 recordings. The EDM kit is released under the Unlicense. The generated credits list every source. See the [production notes](PRODUCTION.md).
