# After the Horizon / 地平线之后

A 120-bar melodic dubstep piece in F# minor at 150 BPM, written in Oxitone with 44 tracks, 45 instrument channels and 25 mixer buses. It is the flagship sample project for learning the SDK. Every part of a production of this kind lives in its own functional directory, from the chord table to the master chain.

A plucked synth states C#–E–F# over a low piano F# and A, and the piano answers in the next bar. Cello joins in bar 3 and the guitar picks between the plucks from bar 5. A reversed glass chord anticipates the first build, where two quiet saw voices open beneath the piano. Two sixteen-bar builds lead to two drops. Drop I states the eight-bar hook under a wall of saws, and every second bar a rack of growls answers it. It lands with both crashes and the piano on Dadd9. A soft pad holds A and E across the first two chords of the break until the cello enters. Drop II is a sixteen-bar cut-up in the manner of complextro and hard brostep: talking growls, metal stabs, torn saws, pulse arpeggios and a scream that sings C#–E–F# trade places on nearly every eighth, with four bars of four on the floor in the middle. A G#–B upbeat leads into the sixteen-bar final chorus, where the octave lead joins on D. The stack cuts off at the last backbeat. The piano answers the lead over a quiet kick, cello carries its answer into the outro and guitar replies twice before the final F# minor chord. The export runs 195 seconds including the tail.

## Render and inspect

Run these commands from the repository root.

```sh
pnpm build
pnpm example:horizon:prepare
pnpm example:horizon
```

Preparation builds and hash-pins the song’s 28 standalone `.oxp` plugins in `target/examples/after-the-horizon/plugins/` and `oxp-manifest.json`. Run it again after changing the plugin set. It also prepares the soundpacks including the piano’s close and hall microphones. The native render runs offline with `loadBuiltins: false`, checks the format of every plugin and requires zero plugin faults. Tests use local fixtures.

The render writes a single 48 kHz, 24-bit stereo master WAV to `target/examples/after-the-horizon/`, alongside MIDI, a project snapshot, credits and `report.json`. Programmatic exports use `renderWav` with `stems: "none"` (the default). Check loudness, true peak, drop transients and the break landing on this master.

### Optional diagnostics

Run only the checks you need. The Wasm comparison uses the full native master.

```sh
# Seven excerpts split by mixer bus
pnpm example:horizon:stems
# Full-song channel and bus headroom
pnpm example:horizon:audit
# Native and Wasm master comparison
pnpm build:wasm
pnpm example:horizon:wasm
```

The optional stem export writes seven bus excerpts. `intro-stems/` checks the opening piano, pulse, acoustic answer, drum group, transitions and echo. `drop-stems/`, `drop-ii-stems/` and `final-stems/` contain the first eight bars of Drop I, of Drop II and of the final chorus. `break-stems/`, `reprise-stems/` and `outro-stems/` include two bars of lead-in so the sustained voices cross the section boundaries. Each `report.json` maps filenames to buses. The Wasm comparison is in `target/examples/wasm/report.json`.

The optional full-song audit writes `mix-audit/report.json`. It measures all 45 instrument channels after their faders, all 25 mix buses and the master in offline batches. It checks headroom, silence and continuity of the isolated sub. A separate pass plays 85 piano notes through both microphone channels and checks the level curve and mono compatibility. See `piano-audit/report.json` for each note. Allow several minutes for these passes.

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

| To learn                                    | Read                                                                                                                                                                          | What it shows                                                                                                                                                                                     |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Planning a song as data                     | `src/score/form.ts`, `src/score/harmony.ts`, `src/score/themes.ts`                                                                                                            | Tempo and section map, the phrase plan of each drop, one voicing table for every part, and each eight-bar lead line as a list of notes                                                            |
| Wavetable, additive and noise sound design  | `src/instruments/synth-patches.ts`, `src/instruments/bass-patches.ts`, `src/instruments/growl-patches.ts`, `src/instruments/growl-tables.ts`, `src/instruments/fx-patches.ts` | A 16-voice supersaw, a legato lead with glide, a formant voice, generated growl tables, risers, impacts and a falling sine                                                                        |
| Layering one score over several instruments | `src/score/drum-arrangement.ts`, `src/score/drop.ts`, `src/score/drop-bass.ts`                                                                                                | A track that drives two kick layers, a four-layer backbeat, four saw layers, and one bass line cut across five voices                                                                             |
| Drum writing                                | `src/score/phrasing.ts`, `src/score/percussion-score.ts`, `src/score/drum-fills.ts`, `src/score/drum-arrangement.ts`                                                          | Half-time groove, kick variations per bar, hats spread over two closed samples, a switch to four on the floor, fills at phrase ends, an accelerating build roll                                   |
| Bass writing                                | `src/score/cutup.ts`, `src/score/chorus-cuts.ts`, `src/score/gestures.ts`, `src/score/drop-bass.ts`, `src/automation/growl-motion.ts`, `src/mix/growl-rack.ts`                | A cut-up bass line written as data: each cut names its voice, syllable and pitch bend, and formants follow the vowel after the distortion                                                         |
| Buses, sends and sidechain                  | `src/mix/drum-buses.ts`, `src/mix/buses.ts`, `src/mix/master-chain.ts`                                                                                                        | A drum group bus, filtered reverb and delay returns, a compressor keyed from the kick, mono low end, group compressors and peak control on the buses                                              |
| Gain staging and mastering                  | `src/mix/gain-staging.ts`, `src/mix/master-chain.ts`                                                                                                                          | Input trims, four-band dynamic EQ, spectral peak control, parallel bus compression and a soft clipper and maximizer fitted to −9.9 LUFS with a safety limiter                                     |
| Automation                                  | `src/automation/motion.ts`, `src/automation/timbre-motion.ts`, `src/automation/build-motion.ts`                                                                               | Ducking envelopes built from the drum onsets, filter openings, macro pitch dives, vowel and bend automation per bass cut, echo throws, riser curves                                               |
| Entering and leaving                        | `src/automation/drum-motion.ts`, `src/automation/space-motion.ts`                                                                                                             | A kit that opens through a low-pass, fader and reverb send, a drop that lands on one hit sent to the hall, reverb throws on the last chord of a drop, returns that close before a drop            |
| Builds and transitions                      | `src/score/first-light.ts`, `src/score/build.ts`, `src/score/fx-score.ts`                                                                                                     | Tied chords with a resolving suspension, vocal calls, reverse swells, impacts and the empty beat before each drop                                                                                 |
| Recorded instruments                        | `src/instruments/acoustic-assets.ts`, `src/instruments/piano.ts`, `src/score/piano-score.ts`, `src/score/orchestration.ts`                                                    | Hash-pinned soundpacks, a piano limited to the keys and dynamics it plays, a sustain pedal written into note lengths, a bridge melody on the eighth-note grid, and strings that carry transitions |
| Offline verification                        | `src/export/render.ts`, `src/export/stems.ts`, `src/export/verify.ts`, `src/export/impact-analysis.ts`                                                                        | Loudness, true peak, section levels, the pre-drop gap and the snare measured from the rendered PCM                                                                                                |

To change the song, edit the chorus in `src/score/themes.ts` and `src/score/harmony.ts`, the cuts of Drop II in `src/score/cutup.ts` and their syllables in `src/score/gestures.ts`, the opening pulse in `src/score/pulse.ts`, the piano bookends in `src/score/piano-bookends.ts` and the bridge in `src/score/piano-score.ts`. MIDI export groups percussion on channel 10 and assigns pitched tracks to timbre families in `src/export/midi-export.ts`.

Both pianos play the Headroom Piano by Bengt Nilsson, a Yamaha C3 recorded by a close pair and a hall pair at once. Each piano track drives one channel per pair and plays all five recorded dynamics. `src/instruments/piano-levels.ts` trims every recorded root and `src/instruments/piano-tuning.ts` tunes each one to A = 440 Hz. The piano is licensed under CC BY 4.0, so a published render must credit it as `CREDITS.txt` does. Guitar, strings and the crash are CC0 recordings. The EDM kit is released under the Unlicense. The generated credits list every source. See the [production notes](PRODUCTION.md).
