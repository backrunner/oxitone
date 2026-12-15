# Club collection

This update adds 64 sounds to the [factory library](GENRE-BANK.md) and revises 11 Open Sky
patches. Each of the eight genre packs has at least two sounds for each of the seven roles.
Choose a package to stay within one bank. A genre search for Dubstep searches both banks.

| Start in the mix | Package       | Tempo | Added | Total | Suggested use                                                           |
| ---------------: | ------------- | ----: | ----: | ----: | ----------------------------------------------------------------------- |
|           0.00 s | Tidal Grid    |   140 |     6 |    24 | Alternate Floorquake and Flash Crush. Answer with Arena Call.           |
|           8.66 s | Critical Mass |   150 |    18 |    18 | Hold Core Breach for two beats. Punctuate with short Slag Hammer notes. |
|          16.86 s | Highline      |   128 |    18 |    18 | Put Overpass between kicks and play Beacon Line over Festival Flags.    |
|          26.16 s | Chrome Bounce |   126 |    18 |    18 | Overlap Elastic Club notes to glide. Leave gaps around Tin Roof.        |
|          35.58 s | Open Sky      |   150 |     4 |    22 | Play a full chord on Cloud Lifts and just the root on Dayglow Stack.    |

The times refer to `Club-Showcase.wav`. The five four-bar sketches use native synthesis for
every part, including the kick, rim, snare and hats. `Club-Solos.wav` runs through four
individual sounds per package in the same order. Each WAV has a JSON cue sheet.
The [arrangement source](../src/instruments/club-demo.ts) shows the notes and relative channel levels.

## Sound design and sources

The [reference log](../../../benchmarks/results/2026-12-15-club-references.json) records the URLs,
IDs, audio hashes and measurements for 34 public PresetShare previews from 19 Vital, 13 Serum
and 2 Serum 2 entries. Only the public preview audio was analyzed. These are original Oxitone
patches. No third-party patch reader, vendor tables or reference audio are included.

- [Growl & Crunch](https://presetshare.com/p25908) suggests moving the scream control.
  [Metal Tearout](https://presetshare.com/p17514) provides a harder attack reference.
  On the new Dubstep basses, move **Throat** through the body table, automate **Edge**
  to answer it, and use **Floor** to trim the root if layering a separate sub. The upper
  oscillators run through a different stereo bus from the main body. The attack envelope
  changes pitch and noise while two cycles move the formants at different speeds.
  Critical Mass uses a metallic upper comb, stronger drive and darker filter movement.
- The [festival lead](https://presetshare.com/p5818) and
  [Progressive House pluck/stab](https://presetshare.com/p8919) prompted separate sustained
  and percussive layers in Highline. Beat-synced amplitude movement makes room for a kick.
  Adjust the fader envelope if the mix already uses sidechain compression.
- [Future House Bass](https://presetshare.com/p162) and [Future Bounce](https://presetshare.com/p6223)
  informed the short, sharply pitched strike in Chrome Bounce. **Thump** scales oscillator B,
  with an independent decay on its pitch. **Sub** changes the centered low support.
- [Gliding Future Bass Chords](https://presetshare.com/p21137) and
  [Pulsing Chords](https://presetshare.com/p20721) guided the Open Sky comparisons.
  The revision opens filters, changes harmonic layers and uses selective high-band gain.
  Bell, lead, pluck, bass and texture patches have their own adjustments. Both sub designs
  keep their original settings. The drive initialization change also affects their attacks.

## What the comparisons establish

The [spectrum script](../../../scripts/smoke/instruments/club-spectrum.py) measures both channels at 48 kHz
using 2,048-sample Hann windows, a 512-sample hop and a frame-power gate 35 dB below
the strongest frame. Band values are decibels relative to total spectral energy.
Crest is the peak level above the RMS of active frames. Median values below use the listed
subsets. The heavy references include a Reese. The Open Sky subset uses the four prior chords.

| Subset                   | Preview / factory count | Preview / factory 6–15 kHz (dB) | Preview / factory crest (dB) |
| ------------------------ | ----------------------: | ------------------------------: | ---------------------------: |
| Tidal Grid, new basses   |                   6 / 4 |                 −14.69 / −15.81 |                 10.98 / 8.86 |
| Critical Mass, basses    |                   6 / 6 |                 −12.30 / −13.24 |                 11.13 / 9.02 |
| Highline, leads          |                   3 / 3 |                 −13.70 / −16.18 |                15.35 / 14.72 |
| Highline, plucks         |                   2 / 3 |                 −27.48 / −20.42 |                15.17 / 19.51 |
| Chrome Bounce, basses    |                   5 / 4 |                 −17.58 / −20.45 |                12.50 / 12.42 |
| Open Sky, revised chords |                   8 / 4 |                 −12.27 / −14.68 |                13.74 / 15.19 |

Preview melodies, pitch registers, backing tracks, encoding and external processing vary.
These small groups help guide voicing. They cannot establish commercial parity. Highline
plucks have more upper energy than the two pluck references. Audition them under the lead
before opening the cutoff. The heavy basses are denser than the median of the reference group.

### Same-score comparison

`Open-Sky-AB.wav` alternates A (original) and B (revised) at −22 LUFS per clip.
Each pair uses the same notes, timing, velocities, seed, tempo and block size.
All three reels use a fixed gain per section and a final 15 ms tail fade.
The [audition script](../../../scripts/smoke/instruments/club-audition.py) verifies the decoded 24-bit WAVs
to within 0.01 LU and checks peaks after 4× resampling.

| Chord        | A / B start (s) | A / B 6–15 kHz (dB) |
| ------------ | --------------: | ------------------: |
| Cloud Lifts  |         0 / 3.5 |     −21.27 / −11.72 |
| Ribbon Chop  |        7 / 10.5 |     −28.11 / −13.93 |
| Skyline Lift |       14 / 17.5 |     −20.22 / −15.43 |
| Velour Wave  |       21 / 24.5 |     −27.43 / −18.55 |

Median upper-band share rose from −24.35 to −14.68 dB. The [full audit](../../../benchmarks/results/2026-12-15-club.json)
also records spectral centroids and mono fold-down. A separate controlled rerender isolated
the effect of initializing Saturator and Distortion at the authored values. Removing the
first-block gain ramp reduced median crest on the six Critical Mass basses from 14.38 to
9.02 dB. Subsequent edits retain smoothing.

## Reproduction

After the [full bank renders](GENRE-BANK.md#reproduce-the-measurements), run from the repository root.

```sh
node examples/offline/src/instruments/club-demo.ts
uv run scripts/smoke/instruments/club-audition.py
uv run scripts/smoke/instruments/club-spectrum.py target/examples/genre-bank
```

To include the historic A/B, append `--before <saved-folder>` to the audition command.
That folder must contain the pre-revision Open Sky WAVs and matching snapshot JSON files.
For independent reference checks, supply locally obtained previews named by their numeric IDs,
such as `25908.mp3`, and use the reference log as the manifest.

```sh
uv run scripts/smoke/instruments/club-spectrum.py <preview-folder> --previews benchmarks/results/2026-12-15-club-references.json
```

Compare the hashes as well as the values. Creators may change their public previews.
