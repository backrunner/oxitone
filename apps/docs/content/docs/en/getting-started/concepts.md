---
title: "Architecture & Concepts"
description: "The TypeScript/Rust boundary, realtime callback constraints, beat vs. integer-frame time domains, and live graph hot-swaps."
order: 2
---

Oxitone splits music production into two layers: TypeScript handles declarative authoring and project state, while Rust handles graph compilation, DSP execution, and audio export. Keeping those concerns separate lets you manage songs like ordinary source code without letting JavaScript garbage collection or script rebuilds affect playback.

## Responsibilities by Layer

| Layer | Location | Responsibilities |
| --- | --- | --- |
| Authoring & Control | `packages/*` (TypeScript) | Build `Project`, patterns, synth/effect configurations, automation lanes, and versioned snapshots; resolve `oxitone.json` plugins and coordinate DAW source edits |
| Realtime Engine | `crates/*` (Rust) | Graph compilation, sample-accurate scheduling, built-in and OXP / Plugin ABI DSP, sample decoding, bus mixing, CoreAudio I/O, offline WAV/MIDI export, and Wasm builds |

The two layers communicate exclusively through versioned structures defined in `@oxitone/protocol`. Once a snapshot is compiled, playback runs independently of any JS runtime.

## Realtime Callback Constraints

Every Rust audio block obeys four rules:

- **No heap allocation**: Voice buffers, delay lines, parameter smoothers, and scratch buffers are allocated ahead of time during graph compilation.
- **No locks or blocking I/O**: Control and audio threads communicate over lock-free rings and atomic graph swaps; callbacks never wait on mutexes or touch the filesystem.
- **No JavaScript or N-API**: TypeScript rebuilds or GC pauses never interrupt live playback.
- **Deterministic output**: With a fixed `seed`, sample rate, and `blockSize`, renders produce identical PCM samples across Node 24, Bun, Deno, and Wasm.

## Time Domains: Beats, Physical Units, and Integer Frames

- **Arrangement uses beats**: Note starts, durations, clip positions, and automation axes use beats so they naturally track step, linear, and exponential tempo changes as well as time-signature shifts.
- **DSP controls use physical units**: Envelopes use seconds, filters use Hz, levels use dB, and delays support both beat-synced and millisecond values.
- **Scheduling uses 64-bit integer frames**: During compilation, Rust resolves musical positions onto integer sample frames to prevent floating-point drift.

## Live Graph Reload

During `oxitone preview` and `oxitone daw` watch sessions:

1. A worker evaluates your TypeScript entry into a fresh immutable snapshot.
2. Rust validates the snapshot, checks referenced `.oxp` plugins and samples, and compiles the next audio graph off the audio thread.
3. Syntax or validation errors surface as diagnostics while the previous valid graph keeps playing.
4. Valid graphs swap in cleanly at a block boundary.

## Hardware-Free Testing

Automated test suites never open system speakers or alter the host's selected audio device:

- Native transport tests use `audioBackend: "simulated"`, exercising the Rust worker, ring buffer, and PCM callback without CoreAudio.
- Browser suites require `AudioContext({ sinkId: { type: "none" } })` and fail if a silent no-device sink is unavailable.
