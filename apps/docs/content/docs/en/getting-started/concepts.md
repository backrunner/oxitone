---
title: "Architecture & Core Concepts"
description: "How Oxitone separates declarative TypeScript authoring from deterministic Rust realtime DSP, time domains, and lock-free graph hot-swaps."
order: 2
---

Oxitone is built to give **music composition the rigor of version-controlled software** without compromising **realtime audio determinism**.

## Two-Layer Architecture

| Layer | Implementation | Responsibilities |
| --- | --- | --- |
| **Authoring & Control** | TypeScript (`packages/*`) | Declarative `Project`, patterns, synth/effect specs, automation, `oxitone.json` OXP resolution, versioned wire snapshots, and DAW source transactions |
| **Realtime Audio Engine** | Rust (`crates/*`) | Graph compilation, sample-accurate scheduling, built-in & OXP/ABI v3 DSP, sample decoding, bus routing, CoreAudio I/O, offline WAV/MIDI export, and Wasm |

TypeScript and Rust communicate exclusively through **versioned canonical snapshots and commands** (`@oxitone/protocol`). Once compiled, playback runs independently of any JavaScript engine.

## Realtime Audio Invariants

Every Rust realtime audio block obeys four hard constraints:

- **Allocation-free**: Voice pools, delay lines, parameter smoothers, and scratch buffers are pre-allocated during graph compilation.
- **Lock-free & non-blocking**: Control threads swap compiled graphs and deliver parameter events via lock-free rings and atomic handles—never mutexes or disk I/O.
- **Zero JS / N-API**: Garbage collection, TypeScript rebuilds, or syntax errors in your editor never interrupt audio playback.
- **Deterministic**: Given a fixed `seed`, sample rate, and `blockSize`, offline renders produce identical PCM samples across Node 24, Bun, Deno, and Wasm.

## Time Domains: Beats vs. Integer Frames

- **Musical arrangement uses beats**: Note starts, durations, clip positions, and automation lanes follow tempo maps (step, linear, exponential) and time-signature changes cleanly.
- **DSP parameters use physical units**: Envelopes use seconds, filters use Hz, gain uses dB, and delays support both beat-synced and free millisecond timings.
- **Engine scheduling uses integer frames**: The Rust compiler resolves musical events onto 64-bit sample frames with zero cumulative floating-point drift.

## Live Hot-Swap Workflow

During `oxitone preview` and `oxitone daw` watch sessions:

1. A worker evaluates your TypeScript entry into a detached immutable snapshot.
2. Rust validates the snapshot, verifies required `.oxp` plugins and samples, and compiles the next audio graph off the audio thread.
3. Invalid code or validation errors surface as diagnostics while keeping the last accepted graph playing cleanly.
4. Valid graphs swap in atomically at block boundaries.

## Silent, Hardware-Free Verification

Oxitone's test suites never open system speakers or touch host audio devices:

- Native transport tests run against `audioBackend: "simulated"`;
- Browser suites require `AudioContext({ sinkId: { type: "none" } })` and fail if a silent sink is unavailable.
