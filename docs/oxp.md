# OXP plugins and Plugin ABI

Oxitone decouples audio instruments, effects, and visualizers from the host engine using two aligned standards:

- **Plugin ABI** (`include/oxitone_plugin.h`, `oxitone-plugin` crate): a single C ABI contract (`oxitone_plugin_entry_v1`) shared by third-party plugins and all 52 first-party built-in plugins (7 instruments, 40 effects, 5 DAW visualizers).
- **OXP (Oxitone Plugin)** (`@oxitone/oxp`, `oxitone/oxp`, `oxitone-oxp` crate, `oxitone oxp ...` CLI): a single-plugin packaging and distribution standard supporting both a custom binary container (`OXP1`) and an isomorphic unpacked directory bundle (`*.oxp/`), cross-architecture binaries, declarative UIs, generated TypeScript types, and Node.js-style project-local + global resolution via `oxitone.json`.

For the full binary wire layout and normative invariants, see [.agents/docs/27-oxp-plugin-standard.md](../.agents/docs/27-oxp-plugin-standard.md) and [.agents/docs/08-plugin-abi.md](../.agents/docs/08-plugin-abi.md).

## Package formats: solid vs. bundle

Every `.oxp` package contains **one plugin** and uses the exact same internal logical layout in both formats:

```text
<pluginId>.oxp (solid OXP1 file or *.oxp/ directory bundle)
  oxp.json                                # Root OxpManifest (oxpVersion: 1)
  binaries/
    darwin-universal/lib<name>.dylib      # Optional universal macOS binary
    darwin-arm64/lib<name>.dylib
    darwin-x86_64/lib<name>.dylib
    windows-x86_64/<name>.dll
    windows-arm64/<name>.dll
    linux-x86_64-gnu/lib<name>.so
    linux-arm64-gnu/lib<name>.so
    linux-x86_64-musl/lib<name>.so
    linux-arm64-musl/lib<name>.so
    wasm32-oxp/<name>.wasm
  ui/panel.json                           # Optional declarative GPUI panel
  types/index.d.ts                        # Auto-generated @oxitone/core module augmentation
  presets/<id>.json                       # Optional plugin presets
  resources/...                           # Optional embedded assets
```

Developers choose the output format at pack time:

| Format   | Output       | Highlights                                                                                                                      |
| -------- | ------------ | ------------------------------------------------------------------------------------------------------------------------------- |
| `solid`  | Single file  | Custom `OXP1` container (`deflate` or 4 KiB-aligned `store`), O(1) `oxp.json` reads, CRC32 + SHA-256 verification, cached load. |
| `bundle` | `*.oxp/` dir | Isomorphic directory tree, zero-copy `dlopen`, fast local iteration, macOS codesign friendly, canonical directory SHA-256.      |

Solid `.oxp` archives extract their selected native target atomically to `<cacheDir>/<binarySha256>/<target>/<filename>`, verifying SHA-256 and permissions on every load. Directory bundles reject symlinks and special files and load the verified binary in place.

## Cross-architecture targets

`oxpTargetIdSchema` defines the target resolution priority for each host platform:

| Host platform  | Resolution priority (highest first)       | Format   |
| -------------- | ----------------------------------------- | -------- |
| macOS arm64    | `darwin-arm64` -> `darwin-universal`      | `cdylib` |
| macOS x86_64   | `darwin-x86_64` -> `darwin-universal`     | `cdylib` |
| Windows x86_64 | `windows-x86_64`                          | `cdylib` |
| Windows arm64  | `windows-arm64`                           | `cdylib` |
| Linux x86_64   | `linux-x86_64-gnu` -> `linux-x86_64-musl` | `cdylib` |
| Linux arm64    | `linux-arm64-gnu` -> `linux-arm64-musl`   | `cdylib` |
| Browser / Wasm | `wasm32-oxp`                              | `wasm`   |

## CLI workflow (`oxitone oxp`)

```sh
# Scaffold a new compiling Plugin ABI Rust or C plugin project + oxp-pack.json + ui/panel.json
oxitone oxp init acme.gain --lang rust --kind effect --name "Acme Gain" --vendor "Acme Audio"

# Pack from a declarative oxp-pack.json config (recommended for repeatable builds)
oxitone oxp pack --config oxp-pack.json

# Or pack directly via flags (solid OXP1 or unpacked directory bundle)
oxitone oxp pack \
  --manifest manifest.json \
  --target darwin-arm64=target/release/libacme_gain.dylib \
  --target darwin-x86_64=target/release/libacme_gain_x64.dylib \
  --ui ui/panel.json \
  --preset warm:Warm=presets/warm.json \
  --resource resources/ir.wav=assets/ir.wav \
  --format solid \
  -o dist/acme.gain.oxp

# Pack an uncompressed 4 KiB page-aligned solid archive or directory bundle
oxitone oxp pack --manifest manifest.json --target darwin-arm64=libacme_gain.dylib --compression store --align-4k -o dist/acme.gain.oxp
oxitone oxp pack --manifest manifest.json --target darwin-arm64=libacme_gain.dylib --format bundle -o dist/acme.gain.oxp

# Losslessly convert between solid OXP1 and unpacked *.oxp/ bundle formats
oxitone oxp convert dist/acme.gain.oxp dist/acme.gain.bundle.oxp --format bundle
oxitone oxp convert dist/acme.gain.bundle.oxp dist/acme.gain.solid.oxp --format solid --compression store --align-4k

# Inspect and verify integrity (with optional expected archive/bundle SHA-256)
oxitone oxp inspect dist/acme.gain.oxp
oxitone oxp verify dist/acme.gain.oxp --sha256 <64-hex>

# Install into a project (<project>/plugins/ + oxitone.json) or global plugin dir
oxitone oxp install dist/acme.gain.oxp --project .
oxitone oxp install dist/acme.gain.oxp --global

# List discovered project-local and global plugins (O(1) manifest scan, no dlopen)
oxitone oxp list --project .
oxitone oxp list --global-only

# Generate .oxitone/plugins.d.ts for full IDE parameter autocompletion
oxitone oxp typegen --project .
oxitone oxp typegen --project . --out types/oxitone-plugins.d.ts
```

## Discovery, host compatibility and updates

Add `minHostVersion` and, if needed, `maxHostVersionExclusive` to the plugin manifest.
With `"minHostVersion": "0.1.0"` and `"maxHostVersionExclusive": "0.2.0"`, Oxitone 0.1.2 can
load the plugin and 0.2.0 cannot. These SemVer bounds are independent of `pluginVersion`,
the ABI and the target architecture. Rust authors can set both bounds with
`PluginMeta::min_host_version` and `PluginMeta::max_host_version_exclusive`.

The DAW watches project and global plugin folders. Adding or removing a package refreshes
the catalog within a few seconds without changing the running graph. Run a scan for details,
including unreadable packages and the reason a version is incompatible.

```sh
oxitone oxp scan --project .
oxitone oxp registry ./releases
oxitone oxp configure --registry ./releases/registry.json --mode check
oxitone oxp scan --global
oxitone oxp update --global --check
oxitone oxp update acme.gain --global
```

Publishers can generate `registry.json` from a directory of solid packages. The solid
`pnpm build:oxp` workflow generates it automatically. Keep the index and the files it lists
together. Use a trusted local directory or serve them over HTTPS. For HTTPS, sign the exact
index bytes with Ed25519, serve the raw 64-byte signature at `registry.json.sig`, and
distribute the PEM public key separately. Downloads cannot redirect. Pass the index URL
and `--public-key /path/to/publisher.pem` to `configure`. Keep the private key offline.

No registry is configured by default. After configuration, the DAW checks daily and retries
after an hour on failure. `oxitone oxp configure --mode apply` enables automatic side-by-side
installation in the first user plugin directory. `--mode off` stops background checks.
CI and `OXITONE_NO_UPDATE_CHECK=1` also disable them. The user configuration lives at
`~/.config/oxitone/oxp-updates.json`, overridable via `OXITONE_OXP_CONFIG`.

Updates select a stable version within the installed version's caret range, preserving
publisher, ID, kind and ABI major. Project updates require an explicit `oxitone oxp update --project .`
and respect the project's version limits and locks. A path, archive hash or target hash pins a
dependency. An install or DAW assignment that wrote a lock stays pinned. Review and change
that lock explicitly to select another version. Existing source references keep their
authored versions. A verified download is published alongside the old copy. Pin the old
version to return to it. The updater only manages installed solid OXP files. It skips
registry-only entries, development bundles, prereleases, node_modules, VST3s and embedded plugins.

For SDK integration use `scanOxpPlugins` for the complete local inventory, `writeOxpRegistry`
to publish, and `manageOxpUpdates({ mode, source, projectRoot })` for `scan`, `check` or
`apply`. Scans expose `registryOnly` for compatible missing IDs and `registryError` when the
index is unavailable. Updates require a fresh valid index.

## Private registries and paid plugins

You can use a vendor's HTTPS registry alongside the public catalog. Get its URL, Ed25519
public key, product ID and plugin IDs from the vendor. Verify the key independently.
Have your credential manager set `ACME_TOKEN` and `ACME_LICENSE_ID` for the CLI or DAW process.
Pass only variable names to the CLI. Keep credentials out of your shell history, project
files, plugin manifest and distribution URL.

```sh
oxitone oxp configure --source acme --plugins acme.pro.delay,acme.gain \
  --registry https://plugins.example.invalid/v1/pro/registry.json \
  --public-key ./vendor.pem --product-id pro \
  --token-env ACME_TOKEN --license-id-env ACME_LICENSE_ID --mode check
oxitone oxp scan --global --source acme
oxitone oxp install acme.pro.delay@1.0.0 --source acme --global
oxitone oxp update acme.pro.delay --global --source acme --check
oxitone oxp configure --source acme --mode apply
```

Each named source owns an explicit, disjoint set of IDs. The default catalog, ad hoc
`--registry` and npm installs skip those IDs. The CLI also prevents public npm publication
or staging for a bound ID. `--mode off` pauses background checks and keeps the binding.
`oxitone oxp configure --remove-source acme` releases those IDs. Supply the key and credential
references again when changing the URL. Automatic checks and retries are independent per
source. Use global installation to avoid copying paid binaries into a shared project.

The SDK accepts environment variable references or a callback that obtains short-lived
credentials from your application. The callback runs once for the index and signature,
then again before an archive download. Time spent waiting for it, such as a sign-in
prompt, does not count towards the transfer timeout. The example expects an application-provided
`getVendorGrant` returning `{token, licenseId}`.

```ts
import { readOxpRegistry, type OxpRegistrySource } from "@oxitone/oxp";

const source: OxpRegistrySource = {
  registry: "https://plugins.example.invalid/v1/pro/registry.json",
  publicKey: "./vendor.pem",
  productId: "pro",
  auth: () => getVendorGrant("pro"),
};
const index = await readOxpRegistry(source);
```

Private feeds sign an `access` policy with a public `productId`, `tokenRequired`,
`licenseIdRequired` and optional withdrawals in `revoked`. The reference Worker checks
both `Authorization: Bearer <token>` and `X-Oxitone-License-Id` on every GET. A 401
indicates missing or invalid credentials. A 403 indicates an expired, disabled or
ineligible license. A failed source cannot fall back to npm or replace local copies.
An installed release must still be listed with matching digests to update automatically.
Local playback and rendering remain independent of registry availability.

Vendors can use `writePrivateOxpRegistry` or build a signed product snapshot offline
with a PEM signing key provided to the build process through its environment.

```sh
oxitone oxp registry ./releases/pro --product-id pro --out ./assets \
  --signing-key-env OXP_REGISTRY_SIGNING_KEY
```

See the [Worker template and setup guide](../registry/private/README.md) and
[OpenAPI 3.1 contract](../registry/private/openapi.yaml) to implement the same endpoints
on your own server. Your service owns billing, account authentication and entitlements.
Distribution authorization does not enforce a runtime license.

## Publishing and installing an npm plugin

One npm package carries one solid OXP. The ID `acme.gain` maps to
`@acme/oxp-gain`. The npm version equals the plugin version in the manifest and
native descriptor. Use lowercase letters, digits and hyphens in the scope and slug.
Use a precise SemVer without build metadata. Keep the host version interval separate.

```sh
oxitone oxp publish dist/acme.gain.oxp --repository acme/gain --dry-run --out ./packed
oxitone oxp login
oxitone oxp publish dist/acme.gain.oxp --repository acme/gain --stage
```

The first command runs offline and keeps a verified tarball. A real stage creates
npm state and needs maintainer approval. Omitting both `--stage` and `--dry-run`
publishes directly. Use `--provenance` in the approved GitHub Actions workflow and
`--license-file LICENSE` to include a license. The profile allows a 25 MiB solid
package, generated declarations, a README and an optional license. Scripts and
dependencies are prohibited. The SDK exposes `packOxpNpm`, `publishOxpNpm`,
`verifyOxpTarball` and `downloadOxpNpm`. The latter two take a fresh staging directory.

```sh
oxitone oxp install @acme/oxp-gain@1.0.0 --global
oxitone oxp configure --allow-verified @acme/oxp-gain
oxitone oxp configure --remove-verified @acme/oxp-gain
```

Installers need no npm account. An explicit community install reads the exact public
npm tarball without executing package scripts. Installing native code still requires
trust in its publisher. A configured reviewed catalog requires an approved version
for each listed publisher. The reserved `@oxitone` scope always needs such a catalog.
Updates use the signed catalog and its OXP mirrors, never the npm latest tag.

With global `apply`, official releases can update automatically. Verified publishers
also need catalog permission and per-package user consent. Changing registries or
public key paths clears consent. A withdrawn version is marked `revoked` and its
local files remain available for recovery. Check the warning before loading it.
Projects using standalone builds of embedded plugins should set `plugins.loadBuiltins`
to `false` and supply the required standalone dependencies.

The first-party release plan and review procedure live in `registry/README.md`.
They support single-plugin patches and batches independent of the engine release.

## Packaging SDKs (TypeScript and Rust)

### TypeScript (`oxitone/oxp` / `@oxitone/oxp`)

```ts
import { currentTargetId, inspectOxp, packOxp } from "oxitone/oxp";

const packed = await packOxp({
  outputPath: "dist/acme.gain.oxp",
  format: "solid", // or "bundle"
  compression: "deflate", // or "store" with align4k: true
  plugin: {
    pluginId: "acme.gain",
    pluginVersion: "1.0.0",
    abiMajor: 1,
    abiMinor: 0,
    minHostVersion: "0.1.0",
    kind: "effect",
    inputLayout: "stereo",
    outputLayout: "stereo",
    sidechainInput: false,
    reportsTail: false,
    displayName: "Acme Gain",
    vendor: "Acme Audio",
    license: "MPL-2.0",
    parameters: [
      {
        id: "gain",
        label: "Gain",
        unit: "normalized",
        min: 0,
        max: 2,
        default: 1,
        smoothing: "none",
        rate: "audio",
        automation: true,
        mapping: "linear",
      },
    ],
  },
  targets: [{ target: currentTargetId(), filePath: "target/release/libacme_gain.dylib" }],
  ui: { declarativePath: "ui/panel.json" },
});

const inspected = await inspectOxp(packed.outputPath);
console.log(inspected.oxpSha256, inspected.targets);
```

Additional SDK helpers exported from `oxitone/oxp` / `@oxitone/oxp`:

- `convertOxp(inputPath, outputPath, { format, compression?, align4k? })` — lossless solid ↔ bundle conversion.
- `packOxpFromConfig(configPath, overrides?)` — pack directly from declarative `oxp-pack.json`.
- `listOxpEntries(pkg)`, `listOxpPresets(pkg)`, `readOxpPreset(pkg, id)`, `readOxpResource(pkg, entry)` — verified entry, preset, and resource access.
- `loadProjectOxpManifest(projectRoot)` & `resolveProjectOxp(projectRoot)` — one-call host/script loader returning `policy`, `loadBuiltins`, `dependencies`, `registerOptions`, and bundled `pluginUis`.

### Rust (`oxitone::oxp` / `oxitone-oxp`)

```rust
use oxitone_oxp::{current_target_id, Compression, OxpBuilder, OxpPackFormat, SolidWriteOptions};

let result = OxpBuilder::new(plugin_spec)
    .add_target_file(current_target_id(), "target/release/libacme_gain.dylib", None, None)?
    .with_declarative_ui_file("ui/panel.json")?
    .write(
        "dist/acme.gain.oxp",
        OxpPackFormat::Solid(SolidWriteOptions {
            compression: Compression::DeflateRaw,
            align_4k: false,
        }),
    )?;
```

`oxitone-oxp` also provides `convert_oxp`, `solid_to_bundle`, `bundle_to_solid`, `OxpPackage::list_entries`, `OxpPackage::list_presets`, `OxpPackage::read_preset`, and `OxpPackage::read_resource`.

### Exporting all built-in plugins as standalone `.oxp` packages

All 52 built-ins conform to Plugin ABI and can be compiled individually via `crates/oxp-builtin`. The workspace builder also packages the standalone Bitwave instrument, the standalone Patina vintage character effect, `example.drums` and `fixture.gain`.

```sh
# Build & package all 56 standalone .oxp plugins into target/oxp-plugins/ (incremental cache)
pnpm build:oxp --all

# Build a specific subset or choose bundle format
pnpm build:oxp --plugins oxitone.wavetable,oxitone.limiter,example.drums --format bundle

# Or compile a single built-in cdylib directly
OXITONE_OXP_PLUGIN_ID=oxitone.wavetable cargo build --release -p oxitone-oxp-builtin
```

Both `examples/drum-machine` (`pnpm example:drums`) and `examples/after-the-horizon` (`pnpm example:horizon:prepare && pnpm example:horizon && pnpm example:horizon:stems`) execute purely through standalone `.oxp` packages with `loadBuiltins: false`.

### Bitwave chip synthesizer

Bitwave is an OXP-only instrument with 16 presets. From a built checkout, run `pnpm example:bitwave` to package it and render clean, analog and bitcrushed versions of [Star Hop](../examples/bitwave/README.md) at −17 LUFS. The example uses nine instances of the same instrument with built-ins disabled. For just the plugin, run `pnpm build:oxp --plugins oxitone.bitwave`.

On **Color**, turn up `warmth` for soft saturation and adjust `driveDb` and `toneHz`. Raising `crush` blends in a stereo sample-and-hold with a `crushHz` clock and 3–12 `bits` of quantization. With both mixes at zero, the signal bypasses both stages. The 4× synthesis path reports a fixed 36 frames of latency to the host.

```sh
oxitone oxp install target/oxp-plugins/oxitone.bitwave.oxp --project ./my-song
oxitone oxp typegen --project ./my-song
```

The local build requires `plugins.policy` set to `"any"` in a trusted development project. Install records the package hash in an existing `oxitone.json`. With that dependency in place, the CLI and DAW resolve the native library and panel automatically.

```ts
import { Project, instrumentPlugin } from "oxitone";

const project = new Project();
const lead = project.addChannel({
  name: "Bitwave",
  instrument: instrumentPlugin("oxitone.bitwave", { dutyA: 1, arp: 3, arpRate: 24, clock: 1 }),
});
```

### Patina vintage character & texture processor

Patina (`oxitone.patina`) is an OXP-only six-stage stereo coloration and lo-fi multi-effect with 14 factory presets (`warm-tube`, `dusty-vinyl`, `worn-cassette`, `sp-crunch`, `arcade-crush`, `folded-glitch`, `tube-radio`, `late-night-phone`, `boombox-speaker`, `velvet-felt`, `iron-console`, `reel-master`, `broken-deck`, `shortwave-ghost`). Run `pnpm example:patina` to package it and render [Velvet Attic](../examples/patina/README.md) with built-ins disabled, or run `pnpm build:oxp --plugins oxitone.patina` for the standalone `.oxp`.

It combines passive 3rd-order Lagrange wow/flutter and magnetic oxide dropouts, 2× oversampled Tube/Tape/Transistor/Transformer saturation, companded R-2R sampler / hard bitcrush / wavefold decimation with clock jitter, seven acoustic medium contours (`Flat`, `Vinyl`, `Cassette`, `Tube Radio`, `Telephone`, `Small Speaker`, `Dark Felt`) with resonant HP/LP cuts, envelope-followed vinyl/tape/tube/radio surface textures, and Mid/Side stereo width with sub-bass mono centering (`288` frames PDC at `48 kHz`).

```ts
import { Project, additivePreset, effectPlugin } from "oxitone";

const project = new Project();
const keys = project.addChannel({
  name: "Felt Keys",
  instrument: additivePreset("tineElectricPiano"),
  effectChain: [
    effectPlugin("oxitone.patina", {
      driveMode: 0,
      driveDb: 8.5,
      timbreProfile: 1,
      timbreAmount: 0.75,
      wow: 0.25,
      noiseType: 0,
      noiseLevel: 0.22,
    }),
  ],
});
```

## Project-local and global plugin resolution (`oxitone.json`)

Projects declare `.oxp` dependencies in `oxitone.json` using a Node.js-style project-local + global resolution model:

```json
{
  "formatVersion": 1,
  "entry": "src/song.ts",
  "sourceRoots": ["src"],
  "plugins": {
    "policy": "signed-only",
    "loadBuiltins": true,
    "resolveGlobal": true,
    "directories": ["plugins"],
    "dependencies": {
      "acme.gain": {
        "version": "^1.0.0",
        "scope": "project",
        "sha256": "<64-hex>"
      },
      "acme.reverb": {
        "version": "^2.1.0",
        "scope": "global",
        "sha256": "<64-hex>",
        "targets": {
          "darwin-arm64": { "sha256": "<64-hex>" }
        }
      }
    }
  }
}
```

- **Project-local search directories**: `plugins.directories` (relative paths contained within `projectRoot`) followed by `<projectRoot>/plugins`.
- **Global search directories** (disabled when `plugins.resolveGlobal === false`): `OXITONE_PLUGINS_DIR` (platform path-delimiter separated), then OS defaults:
  - macOS: `~/Library/Audio/Plug-Ins/Oxitone`, `/Library/Audio/Plug-Ins/Oxitone`
  - Linux: `$XDG_DATA_HOME/oxitone/plugins` (default `~/.local/share/oxitone/plugins`), `/usr/local/share/oxitone/plugins`
  - Windows: `%LOCALAPPDATA%\Oxitone\Plugins`, `%CommonProgramFiles%\Oxitone\Plugins`
- **`scope` behavior**:
  - `auto` (default when omitted): resolves the highest SemVer match in project-local directories first, falling back to global directories only if none matches locally.
  - `project`: resolves strictly inside project directories (or an optional project-relative `path`).
  - `global`: resolves strictly from global directories (fails closed when `resolveGlobal: false`).
- **Integrity & trust**: `sha256` locks the `.oxp` container/bundle digest; `targets[target].sha256` locks individual architecture binaries; `policy` is `"signed-only"` (default) or `"any"` for unsigned local development builds.

### Several versions of one plugin

A project can use different versions of the same plugin on different tracks. Finished tracks keep
the version they were made with while new ones use the latest. Name the version in code:

```ts
const finished = project.addChannel({ name: "Pad", instrument: instrumentPlugin("acme.synth@1.0.0") });
const fresh = project.addChannel({ name: "Lead", instrument: instrumentPlugin("acme.synth@2.0.0") });
```

Without a version, the helpers use `1.0.0`. List one dependency per version in `oxitone.json`:

```json
"acme.synth": [
  { "version": "^1.0.0", "scope": "project", "sha256": "<64-hex>" },
  { "version": "^2.0.0", "scope": "project", "sha256": "<64-hex>" }
]
```

- `oxitone oxp install` adds a version beside the existing one. The second file is named
  `<id>@<version>.oxp`.
- An entry without a hash or path resolves every version the project uses within its range.
- Assigning a version in the DAW changes that slot only. Parameters, state, mix and bypass carry over
  when the new version accepts them. Plugin names show their version when a project mixes them.
- `oxitone oxp typegen` writes types for each `"id@version"`.
- A built-in plugin keeps its own version. Other versions of it can load from `.oxp` packages.

## Authoring, host decoupling, and `DAW <=> Code` sync

### Declarative authoring with typed helpers

Run `oxitone oxp typegen --project .` to emit `.oxitone/plugins.d.ts`, which augments `@oxitone/core`'s `OxitonePluginTypes` interface so `plugin()`, `instrumentPlugin()`, and `effectPlugin()` autocomplete parameter IDs and ranges:

```ts
import { Pattern, Project, effectPlugin, instrumentPlugin } from "oxitone";

export default function createProject() {
  const project = new Project({ name: "OXP Song", seed: 42 });
  const lead = project.addChannel({
    name: "Lead",
    instrument: instrumentPlugin("acme.synth", { cutoff: 2400 }),
    effectChain: [effectPlugin("acme.gain", { gain: 0.85 }).withHost({ mix: 0.75 })],
  });
  project
    .addTrack("Lead")
    .use(lead)
    .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 2, velocity: 0.8 }] }))
    .at({ bar: 1 });
  return project;
}
```

### Clean `DAW <=> Code` sync

In `oxitone daw`, assigning a project-local or global `.oxp` plugin from the Plugins library:

1. Verifies the `.oxp` package in an isolated `plugin-worker` process without touching the audio callback.
2. Atomically updates `song.ts` (pure declarative plugin configuration — no `.dylib`/`.so`/`.dll`/`.oxp` paths or inline manifests) and `oxitone.json` (`plugins.dependencies` with `scope` and `sha256` lock) in one Document Service transaction with shared Undo, Redo, and Save.
3. Automatically loads any bundled `ui/panel.json` declarative UI into `pluginUis` (explicit `project.registerPluginUi()` still overrides if present).

In standalone `.ts` projects without `oxitone.json`, DAW assignment falls back cleanly to `.withOxpRegistration({ path, expectedOxpHash, expectedBinaryHash })`.

### Pure `.oxp` decoupled engine (`loadBuiltins: false`)

To run a host, CLI render, or GPUI Preview with zero statically embedded built-in plugins and load every instrument/effect exclusively from `.oxp` packages, set `loadBuiltins: false` in `createEngine`, `project.withLoadBuiltins(false)`, or `oxitone.json` (`plugins.loadBuiltins`):

```ts
import { createEngine, dispose, registerOxp, renderWav } from "oxitone";

const engine = createEngine({ loadBuiltins: false, allowPlugins: "any", audioBackend: "simulated" });
try {
  registerOxp(engine, { path: "plugins/oxitone.wavetable.oxp", expectedOxpHash: "<64-hex>" });
  registerOxp(engine, { path: "plugins/acme.gain.oxp", expectedOxpHash: "<64-hex>" });
  renderWav(engine, snapshot, { path: "mix.wav" });
} finally {
  dispose(engine);
}
```
