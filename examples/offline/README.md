# Offline examples

## Instruments and presets

Run the examples from the repository root after `pnpm build`. Each writes its results under `target/examples/`.

| Example                                    | Source                                                     | Output                            |
| ------------------------------------------ | ---------------------------------------------------------- | --------------------------------- |
| [Wavetable packages](docs/GENRE-BANK.md)   | [genre-bank.ts](src/instruments/genre-bank.ts)             | `genre-bank/` or `packages/<id>/` |
| [Club arrangements](docs/CLUB-BANK.md)     | [club-demo.ts](src/instruments/club-demo.ts)               | `club/`                           |
| [Performance patches](docs/PERFORMANCE.md) | [performance-bank.ts](src/instruments/performance-bank.ts) | `performance-bank/`               |
| [Noise and transitions](docs/NOISE.md)     | [noise-bank.ts](src/instruments/noise-bank.ts)             | `noise-bank/`                     |

See the [offline synth comparison](docs/VITAL-AB.md) for the reference renders. The [instrument checks](../../scripts/smoke/instruments/) cover native and Wasm rendering, loudness matching and spectral analysis.

## Phrase and sample slices

Run the following commands from the repository root.

```sh
pnpm build
pnpm example
```

To choose an output directory, pass the path to the example.

```sh
pnpm --filter @oxitone/example-offline start /absolute/path/to/output
```

- [song.ts](src/song.ts) authors a two-bar phrase with Wavetable, a beat-synced delay
  insert and pan automation.
- [chops.ts](src/chops.ts) imports the rendered phrase through the Rust WAV cache,
  uses Slicer grid markers and reorders the slices under a 150→180 BPM ramp.
- [index.ts](src/index.ts) exports WAV/MIDI/snapshot, saves portable project
  directories and checks the restored sample project's WAV hash against its source.

Outputs default to the ignored `target/examples/offline` directory. The example
runs entirely offline. Open `phrase.wav` and `chops.wav` in an audio player to hear
the results. Open `phrase-project` and `chops-project` with `Project.load`.
