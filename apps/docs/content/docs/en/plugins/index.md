---
title: "Unified Plugin Architecture (ABI v3)"
description: "How Oxitone decouples all 52 first-party plugins and third-party Rust/C plugins through Plugin ABI v3 and the OXP 1.0 packaging standard."
order: 1
---

Oxitone unifies instruments, effects, and DAW visualizers under two aligned specifications while preserving seamless bidirectional `DAW <=> Code` workflows:

- **[Plugin ABI v3](/docs/en/plugins/oxp)** (`include/oxitone_plugin.h`, `oxitone-plugin` crate): a single C ABI entry symbol (`oxitone_plugin_entry_v3`) shared across third-party Rust/C plugins and all **52 first-party plugins** (7 instruments, 40 stereo effects, 5 DAW visualizers).
- **[OXP 1.0 Packaging Standard](/docs/en/plugins/oxp)** (`@oxitone/oxp`, `oxitone/oxp`, `oxitone-oxp` crate, `oxitone oxp ...` CLI): standalone single-plugin distribution supporting both solid `OXP1` binary archives and isomorphic `*.oxp/` directory bundles, cross-architecture binaries, bundled `ui/panel.json` layouts, and generated TypeScript types.
- **[Instrument & Effect Windows](/docs/en/plugins/plugin-ui)**: built-ins, `.oxp` packages, and dynamic libraries share one declarative GPUI layout schema.

## Plugin ABI v3 Highlights

| Capability | Summary |
| --- | --- |
| **Single entry symbol** | Exports `oxitone_plugin_entry_v3` with `abiMajor: 3`, plugin ID, version, I/O channel layout, and parameter descriptors |
| **14 capability flags** | Explicitly advertises resources, dynamic leases, sidechain inputs, host transport, lookahead PDC, structured state, visual probes, and config validation |
| **Extended resources (`OxiResourceViewV3`)** | Passes PCM sample views, loop points (`loop_start_frames` / `loop_end_frames`), and dynamic multi-resource leases |
| **Host transport (`OxiTransportInfoV3`)** | Delivers live BPM, time signature, musical beat position, and play state for tempo-synced DSP |
| **Validation & lookahead PDC** | Exposes `validate_config` and `sync_lookahead_frames` during graph compilation |
| **Zero-dependency Rust SDK** | `crates/plugin` (`oxitone-plugin`) provides safe Rust traits and descriptor helpers decoupled from host internals |

## Built-ins & Pure `.oxp` Mode (`loadBuiltins: false`)

By default (`loadBuiltins: true`), the engine registers the 52 compiled-in first-party plugins for zero-setup workflows. Every first-party plugin also compiles into its own standalone `.oxp` package via `crates/oxp-builtin` (`pnpm build:oxp --all` produces 54 `.oxp` packages).

To run a fully decoupled `.oxp`-only host, disable compiled-in built-ins with `loadBuiltins: false`:

```ts
import { Project } from "oxitone";

const project = new Project();
// Disable compiled-in built-ins; resolve every instrument and effect from project/global .oxp packages
await project.renderWav({
  path: "out.wav",
  loadBuiltins: false,
});
```

End-to-end parity is verified on the 43-track *After the Horizon* production, producing **bitwise identical SHA-256 WAV output** between compiled-in and pure `.oxp` execution.

## Next Steps

- [OXP 1.0 Packaging, Cross-Arch Distribution & `oxitone.json`](/docs/en/plugins/oxp)
- [Instrument & Effect Windows (`ui/panel.json`)](/docs/en/plugins/plugin-ui)
- [40 Built-in Electronic Effects](/docs/en/reference/effects)
