---
title: "Plugin Architecture & ABI"
description: "How all 52 built-in plugins and third-party Rust or C plugins share Plugin ABI and OXP packaging."
order: 1
---

Oxitone builds instruments, effects, and DAW visualizers on two aligned standards so plugins can be packaged and distributed independently without breaking bidirectional `DAW <=> Code` authoring:

- **[Plugin ABI](/docs/en/plugins/oxp)** (`include/oxitone_plugin.h`, `oxitone-plugin` crate): a single C ABI entry symbol (`oxitone_plugin_entry_v1`) shared by external Rust/C plugins and all 52 built-in plugins (7 instruments, 40 stereo effects, 5 visualizers).
- **[OXP Packaging](/docs/en/plugins/oxp)** (`@oxitone/oxp`, `oxitone/oxp`, `oxitone-oxp` crate, `oxitone oxp ...` CLI): standalone single-plugin distribution supporting both solid `OXP1` binary archives and `*.oxp/` directory bundles, multi-arch binaries, `ui/panel.json` layouts, and generated TypeScript types.
- **[Instrument & Effect Windows](/docs/en/plugins/plugin-ui)**: built-ins, `.oxp` packages, and raw dynamic libraries share one declarative GPUI layout schema.

## Plugin ABI Capabilities

| Capability | Summary |
| --- | --- |
| Single entry point | Exports `oxitone_plugin_entry_v1` declaring `abiMajor: 1`, plugin ID, version, I/O layout, and parameter descriptors |
| 14 capability flags | Declares support for resources, dynamic leases, sidechain inputs, host transport, lookahead PDC, structured state, visual probes, and config validation |
| Extended sample view (`OxiResourceViewV1`) | Supplies PCM sample data, loop points (`loop_start_frames` / `loop_end_frames`), and dynamic multi-resource leases |
| Host transport (`OxiTransportInfoV1`) | Delivers live BPM, time signature, musical beat position, and play state for beat-synced DSP |
| Compile-time validation & PDC | Provides `validate_config` and `sync_lookahead_frames` during graph compilation |
| Zero-dependency Rust SDK | `crates/plugin` (`oxitone-plugin`) provides safe Rust traits and descriptor helpers independent of engine internals |

## Built-ins and `loadBuiltins: false`

By default (`loadBuiltins: true`), the engine registers the 52 compiled-in plugins. Every built-in also compiles into a standalone `.oxp` package via `crates/oxp-builtin`. Running `pnpm build:oxp --all` produces 56 packages including Bitwave, Patina, and two examples.

**Bitwave** (`oxitone.bitwave`) is a standalone 8-bit instrument with two pulse oscillators, a stepped triangle, long and short noise loops, and 16 presets. Once your project declares the dependency, use `instrumentPlugin("oxitone.bitwave", { dutyA: 1, arp: 3 })` for a minor arpeggio. On **Color**, raise Warmth for analog saturation or turn up Crush and choose a depth of 3 to 12 bits. Both stages default to bypass and can run together.

Run `pnpm example:bitwave` in the repository to build the native package and render three loudness-matched files under `examples/bitwave/target/` — `star-hop.wav`, `star-hop-analog.wav` and `star-hop-bitcrush.wav`.

**Patina** (`oxitone.patina`) is a standalone six-stage vintage coloration and surface texture effect combining wow/flutter and tape dropouts, 2× oversampled Tube/Tape/Transistor/Transformer saturation, sample-rate decimation and bitcrush/wavefold quantization, seven medium/speaker contours (`Flat`, `Vinyl`, `Cassette`, `Tube Radio`, `Telephone`, `Small Speaker`, `Dark Felt`), envelope-followed vinyl/tape/tube/radio noise, and sub-bass mono centering across a three-page GPUI panel and 14 factory presets. Run `pnpm example:patina` to build the package and render `velvet-attic.wav` under `examples/patina/target/`.

To run a host purely from external `.oxp` packages, pass `loadBuiltins: false`:

```ts
import { Project } from "oxitone";

const project = new Project();
// Disable compiled-in built-ins and load every instrument and effect from .oxp packages
await project.renderWav({
  path: "out.wav",
  loadBuiltins: false,
});
```

End-to-end parity is verified on the 44-track *After the Horizon* project, yielding bitwise identical SHA-256 WAV output in both modes.

## Related Docs

- [OXP & Plugin ABI](/docs/en/plugins/oxp)
- [Instrument & Effect Windows](/docs/en/plugins/plugin-ui)
- [40 Built-in Electronic Effects](/docs/en/reference/effects)
