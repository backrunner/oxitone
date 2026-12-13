# macOS development checks

`.github/workflows/macos.yml` runs on pushes to main and manual dispatch.
Nothing in the repository schedules periodic runs; Dependabot automated
security fixes are disabled at the repository level so it never spawns CI. It checks an Apple Silicon macOS 15 / Node 24 environment and an Intel
macOS 15 / Node 24 environment. The matrix asserts the actual architecture rather
than inferring it from a mutable runner label. Both builds target macOS 13+.

After building the SDK, native addon and Wasm module, both runners install Bun
1.3.14 and Deno 2.9.8. `pnpm test:runtimes` runs an npm consumer under Node 24,
Bun and Deno. It compares WAV and MIDI bytes across hosts and exercises Preview
evaluation, DAW dependency conflicts, editing, saving and reloading atomic file replacements. The test also checks
pure authoring and the native permission error with Deno FFI disabled. Each runner
records repeated DAW edits, saves and project reopens in a separate
`target/ci/source-daw-<runtime>.json` benchmark report for each runtime.

Each fresh checkout installs the repository's pinned pnpm version and frozen
lockfile. The pnpm store and Cargo registry/target are cached between runs;
cheap gates (rustfmt, prettier, repo-wide `eslint .` covering packages,
examples and tooling scripts) run before the builds so common failures stop
the job within a minute. It then builds the native addon, SDK, GPUI viewer bundle and TypeScript examples, checks
generated schema drift and types (`tsc --noEmit` resolves workspace packages
through built `dist` output, so it stays after the build), and runs all Rust/TS tests, the portable offline
examples (including the dynamic drum/effect chain) and focused Slicer, insert,
dynamic-effect, drum DSP and preview-telemetry benchmarks. Preview tests use a real
Unix socket and simulated sink to check watch, transport, rejection and recovery.
No native build output is reused from
the developer checkout. Failures stop the job; the 120-minute bound covers a
cold cache plus the Intel leg. The existing opt-in GPUI layout
benchmark is ignored by the normal Rust test run; functional tests are not skipped.

Tests never open system audio outputs. Native facade transport/latency tests use
`audioBackend: 'simulated'`, exercising the Rust worker, ring and PCM callback without
CoreAudio. Browser tests require `AudioContext({sinkId: {type: 'none'}})` and fail if
the no-device sink is unavailable; Chromium is also launched with `--mute-audio`.
They inspect nonzero PCM upstream of the silent sink, so muting does not weaken DSP
or AudioWorklet assertions. The CI workflow does not install or select audio devices.

Plugin suites build their C/Rust fixtures once in asynchronous setup (up to ten
minutes for a cold build). Functional tests keep separate bounded timeouts; compiler
work must not block Vitest's RPC loop. The root TS runner executes packages in order;
core, CLI and Wasm run one test file at a time with a 30-second default test budget
because their suites include compilation, WAV exports and filesystem round trips.
Longer CLI scenarios declare their own bounds; child processes run asynchronously,
and preview IPC failure always closes the connection and cleans up the viewer. This
avoids many workers preparing separate synth tables at once. These timeouts are
failure bounds, not performance acceptance. Avoid overlapping full Cargo/TS runs and
audio benchmarks when collecting timing evidence.

The native panel smoke deliberately injects syntax, runtime, missing-plugin and
invalid-layout failures. It labels each expected rejection and checks last-good
state/recovery. Raw logs remain under `target/*-panels-watch.log`; use `--verbose`
to stream them. Real failures print the raw log and exit nonzero. Web smoke uses
the dev server's default port 4173; CI passes its private port through `OXITONE_WEB_URL`.

The workflow uploads environment information, silent browser reports/screenshots, Criterion
results and example snapshot/report JSON. Large WAVs and native binaries are not
published as release artifacts. Hosted-runner timing is diagnostic: the jobs do not
compare noisy virtualized measurements with the Apple M4 physical baseline.

VST3 simulated-session conformance keeps worker `deadlineMisses`, load and block-time
histograms in its reports as timing diagnostics. These graphs require background
execution even when the caller requests direct mode. A block taking longer than its
nominal period does not imply an underrun: the render-ahead ring can absorb it, and
shared runners can preempt the worker. Functional gates still require zero `xruns`,
`nanBlocks`, `queueDrops` and plugin faults, alongside exact offline PCM/routing and
source-transaction checks. Physical performance acceptance remains a separate gate.

The MIDI and SysEx playback graphs with three or more helper processes use a
512-frame simulated sink on x64 (10.67 ms at 48 kHz) and 128 frames on arm64.
Both run for over 100 blocks and record the block size. The port, offline
timing comparisons and two-plugin MIDI generator retain 128 frames on both.
The ACE Music hardware probe checks the linked SDK when available and requires
the explicit `NativeUnavailable` result on hosts built without MLX.

These files establish the automation but are not evidence of a successful remote
run. Record the first successful runs in the milestone audit after CI executes.
Physical-device switching/unplugging, 10/60-minute sustained load, minimum macOS
runtime testing, performance budgets, npm installation, signing and notarization
remain separate release gates. `macos.yml` uses no release credentials and does
not publish packages.

## Release automation (npm, GitHub Releases, and Homebrew)

`.github/workflows/release.yml` handles tagged releases (`v*`) and manual dry-run
or OIDC preflight dispatches (`workflow_dispatch`):

- **macOS build matrix (`macos-15` arm64 & `macos-15-intel` x64)**: builds the
  workspace and native Rust `oxitone-cli`, stages platform npm packages (`@oxitone/native-darwin-*`,
  `@oxitone/vst3-host-darwin-*`, `@oxitone/preview-darwin-*`), packs JS/Wasm
  packages and the VS Code VSIX (`oxitone-vscode-v<version>.vsix`) on `arm64`, and builds + smoke-tests self-contained release/Homebrew archives
  (`oxitone-v<version>-darwin-{arm64,x64}.tar.gz`, including `bin/oxitone`, `cli/`, `native/`, `vst3/`, `Oxitone Preview.app`, and `install-receipt.json`) outside the repository.
- **Channel-aware upgrades (`oxitone upgrade`)**: detects `homebrew`, `npm`/`pnpm`/`bun`, `standalone` (`scripts/release/install.sh`, supporting SHA-256 verification, atomic `versions/<ver>` staging, and `oxitone upgrade --rollback`), or `checkout`, while `oxitone project <check|upgrade>` and `oxitone doctor [--project <path>]` verify project/component version compatibility without modifying unrecovered save journals.
- **Code signing**: defaults to verified ad-hoc signing (`codesign --sign -`),
  which is sufficient for npm optional packages and Homebrew Formula installs
  because neither applies a browser quarantine attribute. When Apple Developer
  ID secrets (`APPLE_CERTIFICATE` / `MACOS_DEVELOPER_ID_P12_BASE64`,
  `APPLE_CERTIFICATE_PASSWORD` / `MACOS_DEVELOPER_ID_P12_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, plus optional App Store Connect API key secrets) are
  configured, binaries automatically use hardened Developer ID signing and
  notarization/stapling for `Oxitone Preview.app`.
- **npm publishing**: publishes all 19 public packages in topological order
  (platform binary packages first) via **npm Trusted Publishing (OIDC)** with
  `--provenance` (`id-token: write`, `npm >= 11.5.1`). If `NPM_TOKEN` is set for
  an initial bootstrap release before packages exist on npmjs.com, it uses token
  auth automatically; `workflow_dispatch` with `verify_oidc: true` validates
  Trusted Publisher configuration across all packages.
- **Homebrew tap**: generates `Formula/oxitone.rb` from both macOS archive
  SHA-256 digests (`depends_on "node@24"`, injecting `OXITONE_NATIVE_PATH`,
  `OXITONE_VST3_HOST_PATH`, and `OXITONE_PREVIEW_PATH`), uploads it as an
  artifact, and pushes to `backrunner/homebrew-tap` (overridable via
  `vars.HOMEBREW_TAP_REPO`) when `secrets.HOMEBREW_TAP_TOKEN` is configured.

Keep temporary logs, screenshots and test fixtures under `target/`. Routine cleanup
can remove Cargo compilation caches and temporary test environments while retaining
`target/examples` (generated songs and local plugin libraries), `target/criterion` (comparison baselines),
the preview bundles and the active local tooling. Compilation caches regenerate on
the next build; package `dist` and native bindings are needed to run the current SDK.

Small JSON reports in `benchmarks/results` are versioned; raw benchmark output stays
ignored. Historical measurements are not current acceptance evidence. In particular,
the old 10-minute soak did not maintain a full-song load; its limitations are recorded
in the [review](../.agents/reviews/2026-09-05/README.md).
