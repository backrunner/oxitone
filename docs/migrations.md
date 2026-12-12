# Compatibility and migration notes

The current project format and native protocol are `1.0`. These authoring additions
do not require a wire major bump. Native plugin versions are separate from npm
package versions. Unknown major format/protocol versions are rejected; no major
migration is currently needed or implemented.

| Earlier usage                                | Current API / behavior                                                                                                                                                                                                                                                    |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Installing several authoring packages        | `oxitone` re-exports authoring, presets, sample import and the existing native API; lower layers use `@oxitone/native` to avoid cycles                                                                                                                                    |
| Per-engine-only plugin registration          | `Project.registerPlugin` / `Project.withOxpRegistration` retain verified libraries and `.oxp` packages for future Project engines; existing Session policy still applies                                                                                                  |
| Earlier pre-release plugin ABI drafts        | Unified **Plugin ABI** (`oxitone_plugin_entry_v1`, `abiMajor: 1`, 14 capability flags, `validate_config`, `sync_lookahead_frames`, dynamic resources, transport); superseded pre-release drafts have been removed                                                         |
| Raw `.dylib` + inline manifest in song `.ts` | Package plugins as standalone `.oxp` archives (`OXP1` solid or `*.oxp/` bundle) via `oxitone oxp pack` and declare project/global dependencies in `oxitone.json`; author path-free refs with `plugin()` / `instrumentPlugin()` / `effectPlugin()` + `oxitone oxp typegen` |
| Coupled built-ins only                       | All 52 first-party plugins conform to Plugin ABI and can be compiled individually via `crates/oxp-builtin`; pass `loadBuiltins: false` to run a pure `.oxp` decoupled host                                                                                                |
| Copying parameter objects between projects   | Versioned presets validate native descriptors and can atomically apply Channel settings/resources                                                                                                                                                                         |
| Manual preview scripts                       | `oxitone preview <entry.ts>` supplies GPUI views and dependency watch; factories run in ESM worker processes                                                                                                                                                              |
| Hand-built builtin InstrumentRefs            | `wavetable`, `sampler`, `slicer` return the same declarative references with typed controls                                                                                                                                                                               |
| JSON snapshots only                          | `Project.save` and `Project.load` preserve portable assets and editable builders                                                                                                                                                                                          |
| Restoring an authoring model manually        | `Project.fromSnapshot(snapshot, {assetBaseDir?})` retains IDs, exact beats, order and revision                                                                                                                                                                            |
| Number-only revision access                  | Prefer `revisionBigInt` for persistence; the number getter rejects unsafe integers                                                                                                                                                                                        |
| Metadata-only sample import                  | Existing `importSample(path)` stays read-only; add `cacheDir` for normalized WAV publication                                                                                                                                                                              |
| Source hash used for a cached asset          | Use returned top-level hash/format for playback; original metadata is under provenance                                                                                                                                                                                    |
| Editing a compiled Project                   | Call `session.update()`; `Project.play()` also refreshes the current authoring revision                                                                                                                                                                                   |
| Manual Slicer `tempoFactor`                  | Use `state.tempoSync: 'repitch'` or the helper option; tempoFactor is host-owned and direct assignments now fail                                                                                                                                                          |
| Unknown insert automation paths              | Use `insert.<index>.parameter.<id>`, `insert.<index>.mix` or `.bypass`                                                                                                                                                                                                    |
| CLI snapshots with cwd-relative assets       | Relative assets now resolve beside the input JSON; project directories and their standard manifests are accepted too                                                                                                                                                      |
| Parsing CLI error text                       | Errors now emit JSON on stderr, including stable code/details when available                                                                                                                                                                                              |

Old snapshots may omit provenance and Slicer tempoSync; omission retains read-only
source metadata behavior and off playback respectively. Slicer repitch now follows
the effective Project tempo. Saved projects that explicitly requested repitch can
therefore sound different from the earlier implementation, which ignored that mode.
Sampler/Slicer seek now restarts the ADSR attack consistently; exact audio hashes
after seek can change to match a fresh render.

No caller-owned source files are rewritten by import or project restoration. Save
is explicit. `oxitone.json` accepts an optional `oxitone` SemVer range constraint;
`ProjectDocument.open`, `oxitone preview`, `oxitone build`, and `oxitone project check`
verify CLI and project-local `oxitone`/`@oxitone/core` SDK compatibility before worker
evaluation, while `oxitone project upgrade` explicitly aligns `package.json` and
`oxitone.json` versions (refusing to touch projects with unrecovered `.oxitone-source-save`
journals). Native `.node` addon loading (`getProtocolVersion` + `getEngineVersion`) and
GPUI Preview `state` handshakes (`engineProtocolVersion`) also fail fast with
`ProtocolVersionUnsupported` on component version drift. Unknown extension fields are
currently dropped by schema parsing; round-tripping arbitrary third-party project
metadata is not supported yet.

The unified authoring facade is implemented in `packages/sdk`; the old low-level
facade moved to package name `@oxitone/native` and remains re-exported from `oxitone`.
macOS npm platform distribution is still pending. Do not treat workspace success
as npm release acceptance. Engine policy and parameter smoothing strings now
serialize with the public hyphenated spellings; Rust accepts the old camelCase aliases.
