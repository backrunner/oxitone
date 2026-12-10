---
title: "Project & Engineering"
description: "Required validation checks, macOS Apple Silicon & Intel CI verification, silent audio sink rules, and contributing guidelines."
order: 1
---

Oxitone enforces strict engineering gates across both TypeScript and Rust to guarantee deterministic audio behavior and realtime callback safety.

## Required Local Checks

Before opening a pull request with implementation changes, run:

```sh
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
cargo fmt --all --check
cargo test --workspace
```

For plugin or DSP changes, also verify standalone OXP packaging and focused benchmarks:

```sh
pnpm build:oxp --all
cargo bench -p oxitone-bench --bench plugin_process
```

## In This Section

- [Testing, Benchmarks & macOS CI](/docs/en/project/ci)
- [Contributing & Security](/docs/en/project/contributing)
