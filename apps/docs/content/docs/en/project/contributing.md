---
title: "Contributing & Security"
description: "MPL-2.0 license terms, Conventional Commits, workspace boundaries, and private vulnerability reporting."
order: 3
---

Bug reports, DSP plugins, GPUI fixes, and documentation improvements are welcome.

## Licensing

Oxitone is open-source software licensed under the **Mozilla Public License 2.0 (MPL-2.0)**. The Manrope font used in the brand wordmark is licensed under SIL OFL 1.1, and optional soundpacks retain their upstream CC0 / CC-BY attributions.

## Development Conventions

- **Conventional Commits**: Use `type(scope): description` with lowercase types and scopes (for example, `feat(oxp): add solid container verification`).
- **Workspace boundaries**: Keep public TypeScript contracts in `packages/*/src` and native Rust code in `crates/*`. Do not hand-edit generated files in `packages/native-generated`.
- **Focused source files**: Keep each hand-written source file focused on one responsibility (roughly 150–250 lines, splitting before ~300 lines).
- **No unreleased shims**: While pre-1.0, remove superseded APIs once callers, tests, and documentation have migrated.
- **Keep docs in sync**: Any change to contracts or behavior must update `.agents/docs/`, `docs/`, and tests together.

## Reporting Security Issues

If you find a vulnerability affecting plugin loading, OXP archive verification, path handling, memory safety, or browser sandboxing, please do not open a public issue. Report it privately through GitHub Security Advisories or the instructions in `SECURITY.md`.
