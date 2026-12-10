---
title: "Contributing & Security"
description: "MPL-2.0 licensing, Conventional Commits, module boundary guidelines, and responsible vulnerability disclosure for Oxitone."
order: 3
---

Contributions—whether bug reports, DSP plugins, GPUI improvements, or documentation updates—are warmly welcome.

## Licensing

Oxitone is free and open-source software licensed under the **Mozilla Public License 2.0 (MPL-2.0)**. The Manrope typeface used in the brand wordmark is licensed under SIL OFL 1.1, and optional soundpacks retain their upstream CC0 / CC-BY attributions.

## Development Guidelines

- **Conventional Commits**: Use `type(scope): description` with lowercase types and scopes (for example, `feat(oxp): add solid container verification`).
- **Workspace boundaries**: Keep public TypeScript contracts under `packages/*/src` and native Rust implementations under `crates/*`. Never hand-edit generated bindings in `packages/native-generated`.
- **Focused modules**: Keep each hand-written source file focused on one responsibility (roughly 150–250 lines, splitting before ~300 formatted lines).
- **Pre-1.0 cleanliness**: Remove superseded implementations after migrating callers, tests, and documentation rather than keeping compatibility shims for unreleased contracts.
- **Docs & specs in sync**: Any contract or behavioral change must update `.agents/docs/`, `docs/`, and tests together.

## Reporting Security Issues

If you discover a vulnerability in plugin loading, OXP archive verification, path validation, memory safety, or browser sandboxing, please avoid opening a public issue and report it privately via GitHub Security Advisories or the process documented in the repository's `SECURITY.md`.
