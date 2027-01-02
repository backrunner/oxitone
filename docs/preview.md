# Code-driven project preview

Oxitone Preview is a native GPUI viewer. `oxitone preview` provides transport and display
controls. `oxitone daw song.ts` opens the editable mode: notes, clip placement,
mixer settings, tempo, plugin instances and source automation are written to TypeScript by the
Document Service running in the selected JavaScript runtime. Save persists the owned project sources through its journal.
Closing a modified DAW project offers **Save & close**, **Close without saving**, and
**Cancel**. You can choose **Save & close** while the last edit is being checked.
The window stays open if validation fails, saving fails or a newer edit arrives.

The [VS Code extension](../packages/editor-vscode/README.md) connects linked TypeScript
tabs to the same service, including unsaved edits, conflict review and journal Save.
Install `target/oxitone-vscode.vsix` after building it with
`pnpm --filter oxitone-vscode package`, then run **Oxitone: New Project** to create
a song and open the linked entry, or **Oxitone: Open Project in DAW** for an existing song.
It launches the closest installed CLI in the workspace or `oxitone` on PATH.
You can set `oxitone.executable` to a specific path. Opening a project installs no packages.
Already running sessions print a document socket for **Oxitone: Connect to DAW Session**.
An editor launcher can reserve a private directory and supply `--document-socket <path>`.

## Standalone Mac app

![Glass Harbor playing in Oxitone with the arrangement, piano roll and mixer visible](../assets/screenshots/preview-dark.png)

Open the full-size workspace in [dark mode](../assets/screenshots/preview-dark.png)
or [light mode](../assets/screenshots/preview-light.png).

From a checkout with its dependencies installed, build and open the app.

```sh
pnpm build:daw
open target/release/Oxitone.app
```

The app bundles its own Node runtime, SDK, native engine and VST3 helper.
Both CLI modes also accept `--viewer /path/to/Oxitone.app`.
The build uses the architecture of the current Mac and needs an official
standalone Node 24+ distribution with its license. It signs locally with an ad-hoc identity.
With `pnpm build:daw --zip`, the build also writes `Oxitone-macos-<arch>.zip` next to
the app after extracting and checking the bundle contents and its signature.
Distribution to other Macs requires a separate signing and notarization step.

Select **Glass Harbor** to make an editable copy of the included 24-bar song. Click the
instrument beside **Glass motif** to explore Wavetable, or choose an insert on **Felt keys**
to edit EQ, Delay or Reverb. Press Space for playback. To start your own song, use ⌘N
for a single file, ⇧⌘N for a TypeScript folder, or ⌘O for an existing project.
You can drop one `.oxi` file, project folder, `oxitone.json` or TypeScript entry
on the welcome window. Review the path before allowing the code to run.

To share a walkthrough, grant screen capture permission to your terminal and run
`pnpm demo:daw` after building. The command uses simulated playback and saves
`target/daw-review/release/Glass Harbor Demo.zip` with 13 native screenshots,
two editable projects, an offline WAV and the MIDI tracks. Try **Glass Harbor - Meters.oxi**
to follow the mix. Press Space and click **Spectrum** on Master. Click the FX count on
that strip to open the other four analyzers. The builder checks that the WAV and MIDI
exports are identical with and without the meters.

To browse all 52 built-in devices, run `pnpm gallery:daw` after building. Extract
`target/daw-review/release/Oxitone Panels.zip` and open `index.html` offline.
Each device has a full-size dark panel and a compact light panel. Click an image
to inspect the original capture. Analyzers show playback on a simulated sink.
The link under each pair downloads its own editable `.oxi` from the local
`examples/` folder. In Oxitone, click the instrument icon on the track or the
first insert on the Keys strip. Press Space to play the example phrase.

## Create a song and edit it from either side

Choose **New project…** (⌘N) for a single `.oxi` file or **New TypeScript folder…**
(⇧⌘N) to work with ordinary files. Both default to **Four notes**. To start
without tracks, choose **Empty** first, then use **+ Instrument track** in
the arrangement. On the welcome screen, press ← / → on either new project
command to switch templates. For the steps below, keep **Four notes** selected.

1. Press **⌘E**. In `song.ts`, change `setTempo(120)` to `setTempo(128)`.
   The transport updates as soon as the new draft builds.
2. Drag the first note up a semitone in the piano roll. In the starter,
   `pitch: 60` becomes `pitch: 61`. Draw or erase notes to update the same
   array. Mute or solo **Keys** in the mixer to see `mute` or `solo` change.
   Shared patterns and generators keep their source and can use a local
   edit on the selected clip.
3. Click **+** in Code to add a sibling module. For example, export a value
   from `part-1.ts` and import it from `"./part-1.js"` in `song.ts`.
4. Press **⌘S** to save all files together. You can close Code while it syncs.
   If the draft fails to build, the last valid arrangement stays visible.
   For syntax errors, click **Show error** in the message below the title bar
   to jump to the line that needs attention. Fix it and press **⌘S** again.

Files saved in a folder by an external editor update the DAW. Newly created
TypeScript modules inside the declared source roots appear in Code too. If
both sides changed the same file, review the conflict before saving.

## Single-file projects

An `.oxi` is an editable TypeScript project compressed into one file. Opening, inspecting,
previewing or rendering a song can execute its TypeScript with your account's privileges.
Only run trusted songs. Double-clicking an existing file in Finder asks for confirmation
before the app runs it. You can unpack and review a song without executing it.

```sh
oxitone init draft.oxi
oxitone daw draft.oxi
oxitone unpack draft.oxi -o ./song
oxitone pack ./song -o version-two.oxi
oxitone project check version-two.oxi
oxitone preview version-two.oxi
oxitone render version-two.oxi mix.wav
oxitone export-midi version-two.oxi score.mid
```

**Save** writes the current document. With a single file, Oxitone edits a private working
copy and replaces the original only after checking it for outside changes. **Save a Copy
as .oxi…** (⇧⌘S) writes a new file with your current valid edits. Your document stays open
at its original path with the same unsaved changes. If another window has saved over that
path, save a copy before reopening. **Export Audio** (⇧⌘R) waits for your latest edits before it renders. If a draft has
errors, choose **Review in Code** to fix them. The first export is a WAV beside the
song. Click the destination to rename it. Press Enter to accept the new name or Esc
to restore the old one. Repeat exports keep earlier takes and use names like
`Night-2.wav`. Click the folder icon to reveal the saved file in Finder.

To render one track to a file, hover its header in the Playlist and click the export arrow beside
**M** and **S**. **Before mixer** writes the track ahead of its bus. **Through master** includes buses,
sends and the limiter. See [Mixing down one track](api.md#mixing-down-one-track) for the details.
To replace the track with its audio, see [Bouncing a track in place](#bouncing-a-track-in-place).

- Pack a directory containing `oxitone.json`. For a loose TypeScript entry, open it in
  the DAW and save a copy to collect the entry, local imports, drafts and used samples.
- Omit `-o` to add or remove `.oxi` beside the input. Pack and unpack require a new target.
  Unpack before using `build` or `project upgrade`. Read-only preview loads an archive once.
- Review the entire folder, including unreferenced files and local plugins. The packer skips
  common generated directories, VCS metadata, installed dependencies, nested .oxi files and
  common secrets such as .env and .npmrc. It does not apply .gitignore or detect all secrets.
  Keep samples inside the project. Recipients need their own external plugins and dependencies.
- If you build local plugins under `target`, `build` or `dist`, list the containing directory
  in `plugins.directories` or set a dependency's project-relative `path` in `oxitone.json`.
  The packer keeps every direct `.oxp` file or bundle in a listed directory and each explicitly
  named local `.oxp`. It skips other build products. Include a plugin target for the recipient's Mac.
- OXI1 uses one zlib stream and a SHA-256 checksum for integrity. The checksum cannot
  authenticate the author. Only regular files and directories are accepted, up to 65,536
  entries, 8 MiB of index data and 8 GiB of uncompressed contents.

Scripts can use the same packer through `@oxitone/cli/source`. Both operations return
the absolute path of the new file or directory and leave the input intact.

```ts
import { packProject, unpackProject } from "@oxitone/cli/source";

const song = await packProject("./my-song", "./take.oxi");
const folder = await unpackProject(song, "./restored");
```

## Start from this checkout

```sh
pnpm install --frozen-lockfile
pnpm build
pnpm build:preview
pnpm install:cli
pnpm preview examples/offline/src/preview.ts
```

`build:preview` builds the pinned GPUI revision and an unsigned development
`target/release/Oxitone Preview.app`. Runtime Metal shader compilation works with
Xcode Command Line Tools; the separate `metal` compiler is not required. For a faster
debug build use `node scripts/build-preview.mjs --debug`. Native UI builds are macOS
only. GPUI enables both `font-kit` (native fonts, including fallback for multilingual
text) and `runtime_shaders`; the GUI rejects an empty system font catalog rather than
silently drawing a window without text. Signed npm platform distribution and minimum-macOS runtime acceptance remain
release gates.
Rebuilding replaces the bundle executable atomically with a fresh inode, avoiding
macOS code-signature cache failures after overwriting a previously launched binary.

`pnpm install:cli` builds the CLI and `oxitone` SDK, keeps the CLI entry executable across
workspace rebuilds, links `~/.local/bin/oxitone`, and reports whether `Oxitone Preview.app` is
ready. Put `~/.local/bin` on your shell PATH if it is not there already. Both `oxitone daw` and
`oxitone preview` then work from any directory and prefer the release `Oxitone Preview.app` bundle
(falling back to debug). Standalone projects outside this checkout that import `oxitone` or
`@oxitone/*` without local `node_modules` fall back to this checkout's built packages, while
project-local installations still take precedence. Existing installations at the bin path are not
overwritten. Use `node scripts/install-cli.mjs <bin-directory>` for a different directory. The
checkout and installed workspace dependencies must remain.

For the full melodic dubstep project, from the repository root:

```sh
pnpm example:horizon:prepare
oxitone daw examples/after-the-horizon
oxitone preview examples/after-the-horizon
```

The default watch mode follows imported arrangement, patch and mix files. Directories containing
`oxitone.json` resolve `entry`, `sourceRoots`, `exclude`, and `plugins` (project-local and global
`.oxp` dependencies, SHA-256 locks, and trust policy; see [OXP & Plugin ABI](oxp.md)) automatically
while keeping `package.json`, assets, and save journals at the project root; direct `.ts` entry
paths continue to work as well.
Preview opens stopped; press Space or Play to listen. Absolute entry paths work outside the checkout.

## Build a JavaScript module

```sh
oxitone build examples/after-the-horizon -o target/examples/after-the-horizon.mjs
oxitone preview target/examples/after-the-horizon.mjs
# To rebuild the file on edits, run this in a separate terminal:
oxitone build examples/after-the-horizon -o target/examples/after-the-horizon.mjs --watch
```

Both `build` and `preview` use esbuild to combine local imports/exports, JSON and
statically resolvable dynamic imports into **one ESM JavaScript file**, including
its source map. Preview executes that file in a fresh process of the same runtime on each rebuild.
Syntax failures leave the previous artifact and accepted preview intact. Native
validation and runtime errors keep the previous accepted graph in Preview.

Installed JavaScript npm entries, the native SDK binary, samples and dylibs retain
their source-relative locations. With Deno, bare package imports that resolve to raw
TypeScript are compiled into the bundle. Explicit `npm:` imports use Deno's resolver
and the project's installed packages.
Nonliteral runtime imports/file reads still require those resources and explicit `--watch-path`
when watching them. Use the portable project format for relocating sample assets.

The drum-machine project uses real dynamic instrument and effect libraries:

```sh
pnpm example:drums
pnpm preview examples/drum-machine/src/preview/song.ts
```

To explore bus sends and sidechains, use the routed version of the same song:

```sh
pnpm preview examples/drum-machine/src/preview/mixer.ts
```

It routes instruments through Drum/Music buses, adds Room reverb and Tape echo returns,
and includes pre/post-fader sends, an automated send and a drum sidechain into the
Music bus compressor. This preview loads the built-in catalog alongside the two
hash-pinned external plugins. The original song preview and export use standalone OXP packages.

Change `examples/drum-machine/src/score/song.ts` while it plays. The runner watches local
static imports, evaluates the project, and sends each changed snapshot to
the native viewer. Compilation and graph swaps use the Rust engine; no JavaScript
executes in its audio worker or CoreAudio callback.

## Entry contract

From a built checkout, launch the DAW with the runtime you want to evaluate your project.

```sh
bun run --bun packages/cli/dist/index.js daw examples/offline/src/preview.ts
deno run --node-modules-dir=manual --allow-read --allow-write --allow-env --allow-run --allow-ffi --allow-sys --allow-net \
  packages/cli/dist/index.js daw examples/offline/src/preview.ts
```

The Deno DAW uses child processes for esbuild, project evaluation and the native
viewer, and local sockets for IPC. An interactive Deno session can omit
`--allow-net` and approve the generated socket paths when prompted. Evaluation workers receive the parent's full
grants and authorized project, bundle and worker directories for path-scoped
read, write or FFI access. Other scoped grants stay with the parent.

Use an ESM TypeScript project (`"type": "module"` in package.json, or a `.mts` entry).
Default-export a Project or a sync/async factory returning one. Named `createProject`
and `project` exports are accepted too:

```ts
import { Project, Pattern, wavetable } from "oxitone";

export default function createProject() {
  const project = new Project({ name: "Live code", seed: 42 });
  const keys = project.addChannel({ name: "Keys", instrument: wavetable() });
  project
    .addTrack("Phrase")
    .use(keys)
    .add(new Pattern({ lengthBeats: 4, notes: [{ pitch: 60, start: 0, duration: 1, velocity: 0.8 }] }))
    .at({ bar: 1 })
    .loop(8);
  return project;
}
```

Factories should describe the music without starting playback themselves. They run
again on every change. Each source module's `import.meta.url`, `import.meta.dirname`
and `import.meta.filename` remain anchored to the source file after bundling;
npm packages are resolved in the author's package scope and kept external.
`__oxitoneSourceDirectory` is a reserved bundle export used for default asset lookup.
Return `{project, assetBaseDir}` to resolve relative sample URIs from a particular
directory; a loaded Project's resource directory is retained automatically.

Declare `.oxp` plugin dependencies in `oxitone.json` (`plugins.dependencies`) for automatic
project-local/global resolution, or register explicit `.oxp` packages / dynamic libraries with
`Project.withOxpRegistration` / `Project.registerPlugin` before returning the Project. Paths,
checked hashes and explicit plugin policy travel separately from the musical snapshot. Runtime
network downloading is never performed.

Useful options:

| Option                | Behavior                                                                      |
| --------------------- | ----------------------------------------------------------------------------- |
| `--watch`             | Default; debounce source changes by 150 ms                                    |
| `--no-watch`          | Execute once and keep the viewer open                                         |
| `--watch-path <path>` | Also watch a runtime-read file/directory or dynamic import; repeatable        |
| `--viewer <path>`     | Use an installed binary or macOS `.app` bundle                                |
| `--headless`          | Use the native compiler and simulated sink without GPUI for integration tests |

Each execution has a 10-second timeout and 64 MiB result limit. Syntax/runtime
errors and rejected native graphs appear in diagnostics while the previous graph
keeps playing. Unchanged valid content is skipped; rejected content can retry on
the next watched event. Source associations preserve selection without adding IDs
to your code; a fixed seed keeps generated music deterministic. Dynamic-library source changes require an
explicit rebuild of the library and another authoring run.

## Workspace controls

The integrated header replaces the separate system title bar while retaining the
native macOS close, minimize and fullscreen buttons. Drag the project title area
to move the window; double-click follows your macOS title-bar preference. Editor
navigation stays independent of the drag area, and fullscreen removes the button gutter.

All panels follow the system's light or dark appearance, including changes while
the viewer is open. Notes, meters, diagnostics and control states use matching
palettes. Appearance changes are display-only and do not rebuild the music.
Panels share one type scale, corner radii and control heights. Time without content
(past a Pattern's length, after the song end and below the last track) is dimmed
and hatched; the Pattern area stays editable there. An empty Pattern shows a
drawing hint in the piano roll.

In DAW mode, drag a knob vertically or a fader horizontally. Hold Shift for fine
adjustments, double-click to reset or press Escape during a drag to cancel it.
The panel previews the new value as you drag. Release to apply one undoable edit
to that instance. The code button opens settings for exact values and edit scope.
Read-only previews show the source settings. Output meters refer to the channel
or bus after the entire chain.

In Wavetable, choose a signal path under **Tone** to activate the second filter.
Drag a numbered point under **Curves** or expand **Point values** to adjust it.
Under **Routing**, choose a source, select its target and move **Amount** away
from zero. Set **Source** to **Off** to disable a route without renumbering the
others. In a small window, use the strip just below the tabs to switch groups.

Plugins is a compact name/type list with search and All/Instruments/Effects filters.
Select a row with a click or the arrow keys; ⌘/Ctrl+F searches. **Used in project**
opens instance shortcuts, and **Details** reveals package information and maintenance
actions. Enter toggles usage shortcuts and Escape closes the drawer. Browsing the
library does not change an open settings editor. Add package remains in the toolbar;
the library does not show parameter tables. Use **+ Add FX** on a strip or in Mixer
Chain, or **Replace…** in a slot menu to open a picker for that slot. Select a
compatible plugin and press Enter or Add/Replace.

Click the **FX** count on a Mixer strip to open **Chain** below the mixer. It follows the
selected Channel, Bus or Master. The instrument (if present) and numbered effects run
from left to right in signal order. **+N more** jumps to the first hidden effect.
Scroll through devices or switch to compact mode to see more at once.

With the Mixer focused, press ⌘/Ctrl+F to find an effect by name or slot (e.g. `#07`).
**Bypassed** limits results to bypassed effects. Enter and Shift+Enter cycle through
matches while the full signal path stays visible in order. Click a title to open the
plugin window. In DAW mode, drag the title to reorder the effect in one undoable edit.
Hold it near an edge to keep scrolling. Drag the device knobs to adjust common parameters.
The power light bypasses an insert. Drag its Dry/Wet knob up or down to
set the mix (Shift for fine steps, double-click for 100%). Right-click the knob to reset it,
**Create automation clip** (a new Track with a flat clip at the current value that opens in
the Automation editor) or **Edit automation**; automated knobs are drawn in gold. Any
automatable instrument, effect, or host (`Bypass`/`Mix`) control inside a plugin panel
supports the same right-click automation (and **+ Auto** / **+ Clip** in the Parameters tab),
using stepped discrete curves and state labels for binary and multi-state enum controls. Right-click
a slot, or use its ⌄ button, for Open editor, Replace…, Bypass, Move earlier/later and Remove.
Strip slots offer the same gestures: each strip shows its instrument, an FX well and sends
as separate areas, and long effect names wrap onto a second line instead of being cut.
You can also drag a plugin out of the Library: drop an effect on a strip or empty Chain
space to append it, or onto an insert to replace that one; drop an instrument on a
channel strip to replace its instrument. The highlighted target and pointer label show
what will happen, and the Library stays open for the next plugin. Built-in, project-local
and global `.oxp` plugins (discovered via O(1) `oxp.json` reads without `dlopen`, with Details
displaying source scope, `.oxp` path, and `solid`/`bundle` format), and verified npm plugins
share the same workflow: assigning an `.oxp` plugin atomically updates clean declarative code
in your `.ts` entry and locks the dependency in `oxitone.json` (shared Undo/Redo/Save), while
musical edits leave package files intact.

- The Playlist has pinned Track headers and a bar ruler. A Track is an arrangement
  container; it can overlap multiple pattern, sample and automation clips. Channels
  own instrument and Mixer routing. Colored pattern clips show
  actual note thumbnails, including repeats and Track tempo overrides. It initially
  fits the project; **Fit** restores this view. Scroll in both axes, Shift-scroll
  horizontally, or ⌘/Ctrl-scroll to zoom. Both scrollbars can be dragged.
  Sample clips and channel-targeted automation are placed directly on the same
  Track lane. Each Track header has **M**ute and **S**olo controls below its name.
  These affect only that Track's placements, even when Tracks share a Channel.
  Muting keeps the timeline length unchanged. **Patterns** opens a compact browser. Drag a Pattern or
  Sample from the browser into any Track; the drop is saved through one Document
  Service transaction. Pattern placement details are secondary to the drag workflow.
- In DAW mode, drag a clip to move it or Shift-drag to copy it. With the Playlist
  focused, ⌘/Ctrl+D duplicates at the clip end, Delete removes it and M toggles it.
  Drag the right edge to change a Pattern/Automation duration or fit a Sample's
  playback window using its existing AUDIO/STRETCH/REPITCH mode. Click a Track's
  colored header strip to enable/disable it. Clips on Tracks with local tempo
  overrides currently require code edits for moving, copying and resizing.
  The clip and its contents follow the pointer directly, including cross-track moves,
  copies, browser insertion and resizing. The final position stays visible while code accepts the edit.
- Click a pattern clip to inspect its notes. The piano roll fits the phrase and keeps
  its keyboard, local bar.beat ruler and velocity lane pinned. Notes and velocity stems
  use the clip's Track color; the grid past the Pattern's length is shaded and editing
  there still extends the Pattern. Scroll to reach all 128
  MIDI keys; Shift-scroll moves through time and ⌘/Ctrl-scroll zooms time. The key-height
  icons or ⌘/Ctrl-Shift-scroll change row height. Middle-drag pans the grid.
  After clicking the grid, use arrows, Page Up/Down and Home/End
  to navigate, **±** to zoom, and **F** to fit. Both scrollbars support dragging.
- Click anywhere in the Playlist ruler/clips/empty lanes or piano ruler/note/velocity
  area to locate precisely, without snapping to a tick. Playback continues if running.
  Double-click or Option/Alt-click there (or a marker) to play from that position.
  Piano positions follow the current clip repetition and Track tempo, clamped to a
  truncated clip's end; outside the clip they use its first repetition.
- Clicking the timeline, piano ruler or a marker flag in the Playlist ruler sets the **cue**,
  shown as a small accent head in the ruler beside the orange playhead.
  Double-click or Option/Alt-click plays from that position. Enter replays from the cue and Stop returns to it.
- The loop button in the titlebar transport (or **L**) toggles the current range, shown
  as an accent brace in the ruler; **Loop clip** uses the selected clip's range.
  Locating outside an enabled loop turns it off. Enabling a loop while outside it
  moves to the loop start. The **?** button in the transport bar opens the shortcut guide.
- Click a Channel or bus strip to select the waveform, Hann-512 spectrum and Mid/Side
  stereo scope. Each strip's rack lists its instrument and insert slots: click a slot to
  open its panel, click the dot to bypass it, right-click to replace or remove it,
  or use **+ Add FX**. Click the strip's output or a send in the inspector to follow
  the route to its destination. In DAW mode, drag level or pan, hold Shift for fine adjustment, or
  double-click to reset. M/S toggles mute/solo. Release commits one undoable source
  edit. Escape cancels. Peak/RMS and note-gate
  highlights come from native playback telemetry.
- Click BPM to edit a static project tempo; Enter commits and Escape cancels.
  Projects with tempo automation or a multisegment tempo map retain their existing
  tempo definition. The input consumes typing without starting playback.
- Master stays at the left of the Mixer. Scroll or use **‹/›** to browse strips;
  **Chain** toggles the device panel along the bottom. **Routing** opens a separate
  sidebar with sends, output and inputs. Both can stay open together.
  Select a bus, then click **+ Send** on a receiving bus. Drag its horizontal
  level control, hold Shift for precision, double-click to reset or press Escape
  to cancel a drag. The Routing panel also exposes send level, pre/post-fader,
  detector-only sidechain and automation status. A Channel's downstream sends are labeled **Sends via [bus]**;
  the sends belong to that bus. Click a route to select/reveal its other endpoint.
  In the DAW, choose **Change output** to route a channel to a different bus.
  **Add send** lists the available destinations for the bus. Press Escape to
  collapse the list. Click the input count on a bus or Master to inspect its sources.
  Related strips show IN/OUT.
  The maximize icon or **F9** gives Mixer the full workspace; restoring returns to the dock.
  Spare bank space shows a compact signal-flow map (first three connections, with the
  complete list in Routing). At small panel heights, Alt-scroll or drag the vertical
  scrollbar to reach lower readouts.
  After clicking the Mixer, Left/Right and Home/End select and reveal a strip;
  Up/Down and Page Up/Down scroll vertically. After clicking Routing, navigation keys
  scroll that panel independently. Meter columns mean **peak and RMS**.
- Drag the horizontal divider above the editors to change their height, or the
  divider between the piano roll and Mixer to change their widths.
- Double-click an instrument strip or click its instrument name under **Chain**;
  click an effect slot to open that instrument/effect in an independent, live-updating
  detail window. See [plugin windows and custom layouts](plugin-ui.md).
- In DAW mode, the `</>` titlebar button, **⌘E** or Views → Code editor opens the code
  editor beside the arrangement, piano roll and mixer. It highlights TypeScript, opens the
  selected Pattern's file (or the project entry) and syncs as you type: edits become
  ordinary draft changes that the DAW re-evaluates, and DAW edits appear in the editor.
  Click **+ Pattern** in the arrangement to edit a new pattern's notes in the piano roll or in Code.
  **Unplaced** means you can edit the notes before adding them to a track. Click an empty
  bar with the Draw tool to include the pattern in playback and MIDI export.
  For an empty arrangement, **+ Instrument track** adds a channel, a track and
  a four-beat pattern at bar 1 in one edit. Draw a note in the piano roll to start.
  Press **⇧⌘E** in Code to browse the project files. Use the arrows to expand
  folders, Enter to open a file or Escape to return to the editor. **⌘P** finds
  files inside collapsed folders too. Type parts of a path in any order (for
  example, `beat synth`), then use ↑/↓ and Enter to open a match. In a narrow
  panel, the folder button opens a drawer. Use **+** to create a `part-N.ts`
  module beside the active source file, and the bin button to delete the open module.
  Undo brings a deleted module back. Switch tabs or close the
  panel while typing and your latest edits still reach the draft. **⌘S** saves after
  validation. If both sides change the same file, choose **Keep mine** or **Use DAW version**.
- The footer shows the document state and native load; click either to open the session
  card with revisions, sample rate, output latency, xruns and plugin faults. Errors appear
  in one row below the titlebar with a plain-language title, the message, the stable code and
  a copy button. **Show all** opens longer messages and the JSON path.

| Shortcut                      | Action                                           |
| ----------------------------- | ------------------------------------------------ |
| Space                         | Play / pause                                     |
| Enter                         | Replay from cue                                  |
| Shift+Space                   | Stop and return to cue                           |
| Option/Alt+Left / Right       | Move one beat backward / forward                 |
| Option/Alt+Shift+Left / Right | Move by one bar using the current time signature |
| Command/Ctrl+Home / End       | Move to project start / end                      |
| `[` / `]`                     | Previous / next marker                           |
| L                             | Toggle loop                                      |
| ?                             | Show shortcut guide; Escape closes it            |

Playback, cue, beat/bar, marker and loop shortcuts also work in plugin windows.
Held toggle keys do not repeatedly start/stop playback; navigation keys can repeat. Plain arrow/Home/End
keys retain their piano, Mixer and detail-panel scrolling behavior.

Meters and scopes refresh around 30 Hz. Fixed rings can drop analysis frames when
the UI falls behind; the strips report drops. Master scope true peak is a 4× estimate
of consumed output, not an export loudness report. Audio runs independently of the
UI and continues if the runner disconnects. Closing the viewer or explicitly
stopping the CLI stops the paired session. A locked macOS desktop can suppress
window refresh while the native engine and IPC continue working.

Changing sample rate or block size after playback starts requires restarting the
viewer. Musical graph swaps keep transport position/loop settings and rebuild voice state; UI-only layout updates reuse audio instances;
they do not promise seamless preservation of sustained voices. Mixer meters remain
display-only; DAW piano/source edits use the bounded document transaction path. Large-project virtualization, signed npm bundles
and physical-device endurance are tracked separately from the current preview.

### Bouncing a track in place

To save CPU in a large project, hover a finished track's header and click the waveform button,
**Bounce in place**. Oxitone renders the track, puts the audio on a new track at the bottom that
feeds the same bus, and switches the original off. The mix sounds the same, including sidechain
ducking, and the original's instruments and effects stop running. Undo reverses it in one step.

To change the part later, switch the original back on with its colored header strip, then delete
the bounced track. Move any automation clips you still need off the bounced track first.

- Automation clips that control a bus, the tempo or another track move to the bounced track, because
  a switched-off track doesn't play its automation.
- A track that feeds several buses can't be bounced in place. Export it to a file instead.
- If another track that is still on uses the same channel, that channel keeps running.
- The audio keeps its timing if you change the tempo later. Bounce again after a tempo change.
- Channel effect tails stop at the end of the project.

## Generator plugins

Open **Views → Generators**. Pick a connected provider or choose **Connect MCP**
to configure one. If you use a token, enter the name of its environment variable.
Click the action you want, then edit its fields. **Enter** accepts the current
field, **Esc** discards your edit and **Shift+Enter** adds a line in long fields.
Each action keeps its own values while you switch tabs.
Open the track selector to choose a destination by name or create a track at placement.
Use the arrow keys in a list, press **Enter** to choose, or **Esc** to dismiss it.

Review the start beat, duration and target track before pressing **Generate** or
**Transform**. Check whether **Reference audio** is selected before sending a
request. Results appear in the Take Bin, where you can place them in the project.

## Developer visual smoke

`node scripts/smoke/smoke-ui.mjs` checks 26 native-window scenarios across dark/light
appearance and standard/minimum sizes, including editing, internal windows, plugin
configuration, plugin assignment, mixer controls, mixer insert reordering/slot menus, library navigation and failed-save recovery. Captures, per-scenario logs and the current
run status are in `target/ui-review/`. Every scenario uses a disposable project and a
simulated audio sink, then reopens the saved TypeScript. It does not certify physical
input devices, IME, VoiceOver or native fullscreen behavior.

The DAW workspace offers Arrange, Piano roll and Mixer views. Use F5/F7/F9 or
the maximize icon to give an editor the whole workspace. Arrange starts with the
timeline above a piano roll and mixer side by side. Click the song overview to locate
a beat, or drag the viewport to scroll without moving playback. Zoom with the pointer
over the beat you want to keep in view. Click a track's device icon to open its instrument.
The dock buttons switch between piano, mixer and both. Click the active button to collapse it. Restore keeps the dock
configuration and sizes. Drag the dividers to resize the arrangement, piano/mixer
split, mixer details, velocity lane and analysis area. Analysis starts collapsed;
the waveform icon in the status bar reveals it. Tool names and shortcuts appear on hover.

In `oxitone daw`, P selects Draw, B selects Paint and E selects Select. Click to
insert and drag to place the note before release; Shift-draw stretches its duration.
Paint fills a continuous passage, including fast vertical and diagonal strokes.
Command/Ctrl-click toggles notes, Command/Ctrl-drag selects a box, Shift-drag copies,
and right-drag erases. Command/Ctrl-A selects all, D with Command/Ctrl duplicates,
Q quantizes starts and Delete removes the selection. Shift-arrows change octave or
duration. The magnet button toggles the selectable snap grid; Alt while inserting or
dragging temporarily releases it for 1/960-beat placement. The grid remains visible
while the magnet is off.
Middle-drag or Command/Ctrl-Alt-drag pans the piano. Command/Ctrl-scroll zooms time;
adding Shift zooms key height around the pointer. Escape
cancels the current gesture. An entire gesture has one undo entry. The grid keeps
extending as you scroll. Drawing, moving, resizing or duplicating beyond the phrase
extends its source length in the same edit, rounded up to a whole beat. Explicit
Playlist clip durations still keep their chosen boundaries. F fits the phrase;
End scrolls to its end. Source updates preserve the current zoom and scroll.
Notes and their velocity handles move directly during a drag; release commits one edit,
and the final notes remain visible until the accepted source replaces them.
Click or sweep across the velocity lane to draw absolute levels from 0 to 127.
A selection limits the stroke to those notes; without a selection it affects every
crossed note, including chords. Softer notes have lower opacity. Right click in the
velocity lane leaves notes intact. Internal floating windows share rounded corners.

Automation offers Points, Draw and Line tools with Linear, Smooth and Step
interpolation. Drag a point, Alt-drag a segment to bend it, or right-click an interior
point to remove it. Command/Ctrl-scroll zooms around the pointer; ordinary scroll
pans. Edits change the source range, including its repeated occurrences in a loop.

Capture the real GPUI window without starting audio playback:

```sh
OXITONE_PREVIEW_CAPTURE="$PWD/target/preview-dark.png" \
OXITONE_PREVIEW_APPEARANCE=dark \
node packages/cli/dist/index.js preview examples/drum-machine/src/preview/song.ts \
  --no-watch --viewer target/release/oxitone-preview
```

Use `light` for the other palette. Optional `OXITONE_PREVIEW_CAPTURE_SIZE=1060x720`
checks the minimum logical window size. `OXITONE_PREVIEW_CAPTURE_NAVIGATION=1`
adds a keyboard-dispatch and scroll/drag-controller smoke using measured view bounds,
then captures the resulting selection and zoom. Use the drum example for this smoke.
The process exits after capture and the CLI cleans up its socket.

With `examples/drum-machine/src/preview/mixer.ts`, `OXITONE_PREVIEW_CAPTURE_MIXER=split|expanded|chain` checks
send values/automation, follows an outgoing send and returns via an incoming route,
and dispatches Home/End to verify independent inspector scrolling before capture.
Use `chain` to show the Music bus devices and routing sidebar together.
For editable routing, run `OXITONE_PREVIEW_CAPTURE_INSERTS=routing node scripts/smoke/smoke-daw.mjs`.
It exercises the output and send selectors, the last of eight user buses, Undo,
Redo and reopening the saved document.
Use it separately from the navigation/plugin capture modes.

For instrument/effect windows, set `OXITONE_PREVIEW_CAPTURE_PLUGIN` to `instrument`,
`synth` (first Wavetable), `effect`, or `info` (effect metadata). This also checks
window reuse, close/reopen, detail keyboard scrolling and the main-window close
path while details remain open. Use the drum example, which has both kinds of plugin.
`OXITONE_PREVIEW_CAPTURE_REVISION=2` waits for an accepted watch update before capture.

After building the workspace, drum example and viewer, run the actual multiwindow
watch smoke with `node scripts/smoke/smoke-preview-details.mjs` (optionally pass a viewer
path). It changes a private temporary entry after the windows open, verifies the new
parameter value and revision in both windows, and writes `target/plugin-details-watch.png`.
It removes the temporary entry and leaves the example source intact.

`OXITONE_PREVIEW_CAPTURE_TRANSPORT=1` runs separately from the other smoke modes.
With the drum example it checks precise pointer controllers using measured bounds,
real GPUI keyboard dispatch, cue/loop behavior and plugin-window
transport shortcuts. It uses the real Rust engine with a simulated sink and never
opens an audio device; ordinary captures do not start playback. This checks control
semantics, not physical mouse hit testing or device/xrun endurance.

These options only apply when `OXITONE_PREVIEW_CAPTURE` is present. Appearance is
overridden on that window; system preferences stay intact. The opt-in redraw driver
also works when a locked macOS desktop suppresses display-link ticks. Screenshots
and controller checks do not replace physical mouse/trackpad, traffic-light,
fullscreen and live system-appearance testing on an unlocked desktop.

`OXITONE_PREVIEW_CAPTURE_EDITING=1 node scripts/smoke/smoke-daw.mjs` additionally checks
batch selection/move/duplicate/resize/Undo and cancellation, then sends targeted
native mouse events through GPUI hit testing to resize the actual dividers, switch
full-workspace editors and restore the split. Combine with
`OXITONE_PREVIEW_CAPTURE_AUTOMATION=1` for curve tension/Undo checks. The fixture
uses a temporary 8-beat pattern and a simulated sink; no system audio device opens.
`OXITONE_PREVIEW_CAPTURE_WORKSPACE=piano|mixer|split` chooses the final screenshot.
With `OXITONE_PREVIEW_CAPTURE_AUTOMATION=1`, the Automation editor is restored after the
workspace gesture checks so the final capture shows the edited curve.
