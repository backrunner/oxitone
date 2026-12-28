---
title: "Project & Engineering"
description: "Required local checks, macOS Apple Silicon and Intel CI coverage, and contributing guidelines."
order: 1
---

This section covers Oxitone's verification checks, CI workflow, engineering conventions, and security reporting process.

## Required Local Checks

Build the workspace before building Wasm and running the checks.
The workspace build replaces `packages/web/dist`, where the web tests look for
both the full and lite engines.

```sh
pnpm build
pnpm build:wasm
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
cargo fmt --all --check
cargo test --workspace
```

For plugin ABI or DSP changes, also verify standalone `.oxp` packaging and the relevant benchmark:

```sh
pnpm build:oxp --all
cargo bench -p oxitone-bench --bench plugin_process
```

## In This Section

- [Testing, Benchmarks & macOS CI](/docs/en/project/ci)
- [Contributing & Security](/docs/en/project/contributing)
