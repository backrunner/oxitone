# Instrument and effect windows

Click the device icon on a track to open its instrument. You can also double-click the
instrument's Mixer strip or click its **FX** count to open **Chain**.
Click an instrument or effect title in the chain to open it. Each slot gets an independent
window; reopening a slot focuses its existing window.

**Panel** shows a native instrument/effect face. Wavetable has Oscillators, Tone,
Modulation, Curves and Routing pages with oscillators, filter, voice/output and ADSR diagrams. The host keeps power and **Mix** visible above effects.
Analyzers pass the audio through and show their tap state in place of the wet mix.
You can set the mix in code.

```ts
import { createAutomationNamespace } from "oxitone";

channel.addEffect({
  pluginId: "oxitone.delay",
  pluginVersion: "1.0.0",
  parameters: { timeBeats: 0.75, feedback: 0.3 },
  mix: 0.25, // 25% wet, 75% dry; omitted mix defaults to 1
});
// Host mix automation is also supported:
channel.automate("insert.0.mix", createAutomationNamespace().constant(0.4));
```

Use your automation namespace when authoring lanes; the insert index identifies
the effect's position in its chain. Mix is supported on Channel, bus and Master inserts.

**Inspect** lists all parameters, source/default provenance and automation markers.
**Specs** expands IDs, ranges, mapping and smoothing. **Assets** and **Info** show
resources, structured state, descriptor and the verified library or `.oxp` package path/format/hash.
**Copy JSON** copies the source reference. Values are source configuration, not
effective automation or smoothing readback. ADSR drawings are source schematics
with an illustrative sustain hold, not a measured live envelope.

Focus a plugin and press **⌘F** to find parameters by label or ID. Try
`cutoff filter2` to narrow the result to a specific oscillator filter.
**In source** and **Automated** limit the results further. Press **Enter** to
return to the list or **Esc** to clear the search. Use **Home** and **End** to
jump to either end. **Specs** uses columns in wider windows and stacks the details on smaller screens.

For an external plugin with more than 32 parameters and no custom layout,
**Panel** shows a searchable list of controls. Continuous parameters have
horizontal faders, and each row includes the ID to distinguish duplicate labels.
The list creates just the visible controls as you scroll.

In `oxitone daw`, drag dials vertically or faders horizontally. The horizontal
travel of each fader follows its visible track, including the host **Mix**
control. Holding Shift gives ten times finer adjustment. Drag an EQ node to
change frequency and gain together; filter nodes control cutoff and resonance.
You can also drag anywhere on the graph to select its nearest node. Hold Option/Alt
while dragging a middle EQ band vertically to change Q alone. The selected node's
values appear below the graph. Compressor graphs edit threshold/makeup (Option/Alt
for knee); gate, limiter and multiband graphs expose threshold, ceiling and crossover/trim nodes.
ADSR handles edit attack, decay/sustain and release directly. Hold Shift for fine
adjustment, double-click to restore a handle's defaults, or press Escape to cancel.
The ADSR time axis stays fixed during a gesture so its nodes follow the pointer;
it fits the envelope again afterward, leaving room to extend Release.
The graph and numeric values preview the gesture together; releasing submits one
source transaction, including both axes. Undo/Redo restores the entire gesture.
Changes follow the selected instance and survive Save/reopen.

Third-party declarative controls use the same instance-scoped source transactions.
Plugin parameter IDs (including dots) remain literal keys, separate from host Mix/Bypass.
VST3 vendor editor changes affect the current runtime instance first: click **Apply state
to code** to capture parameters and the full preset state, then **Save**. Capture verifies
the exact plugin class/hash and instance generation; invalid candidates preserve the
previous source. VST3 values in source are normalized, while C ABI controls use the
descriptor's units. Native editor capture retains the values returned by the plugin.

To record VST3 automation, expand **Record automation** and choose **Touch** or
**Write**. In the searchable panel, find a parameter by name or ID, click **Arm**
beside it and use **Armed** to review the selection. You can choose up to 32
parameters. Click **Start recording** when ready. Selecting a mode or arming a
parameter leaves the project unchanged.

Use the arrows beside a graph title to switch views in a narrow window.
Group buttons stay above the editor on devices with multiple banks of controls.
For instance, choose **Osc C** to see the third oscillator, or click a band in either
EQ to reveal its knobs. Opening a list or switching views leaves your project unchanged.

Standalone `oxitone preview` remains read-only. Plugin panels share the main
window's internal window manager; only the host title bar has native traffic lights.

## Standalone plugin panels

A declarative panel uses the author's title and control order. On narrow windows,
adjacent selectors share a row when even the longest options fit. For instance,
open **Motion** in Bitwave and switch between **Amplifier** and **Pitch motion**
to keep the envelope and timing controls within reach. Widen the window to see
both groups together.

In Circuit Drums, each drum has a local decay multiplier. **Master** adjusts
decay across the whole kit. Reference Gain uses one calibrated fader. The mark
shows the default, which you can restore with a double-click in the DAW.

## Built-in visual controls

Instrument icons and colors carry through the track list, mixer, plugin library and editor.
Turn a dial with a vertical drag. Hold Shift for fine changes, double-click for the default
or press Escape to cancel the gesture. In the DAW, an edit updates the same TypeScript
draft as the other project controls. Each of the 52 built-in devices has a distinct
mark in the library, command palette and editor. Dial readouts match the mixer and
the graph's drag labels. Pan shows **Center** or the distance left or right.
A stereo width of 100% preserves the original width. Phase is in degrees and
tuning uses semitones (st) and cents (ct).

![The three oscillators of Glass Harbor in Wavetable](../assets/screenshots/wavetable.png)

[View the full-size Wavetable panel](../assets/screenshots/wavetable.png)

- **Wavetable** shows a single cycle or twelve stacked slices. Drag the wave to scan
  the table. Open Bank to browse sounds in place. When a bank or custom frames are
  selected, click one of the eight thumbnails to jump to that position.
  **Harmonics** shows the first 32 partials of the displayed cycle.
  In **Tone**, click **Serial**, **Parallel** or **Split** to connect filter two,
  then drag its response point to adjust cutoff and resonance. **Modulation**
  groups the three envelopes above LFOs 1 and 2, macros and fixed destinations.
  In **Curves**, drag a numbered point up or down or open **Point values** for fine control.
  A loop returns to the first point. A one-shot ends at the last point.
  In **Routing**, choose a source, choose a target and set a nonzero **Amount**.
  Choose **Off** in the source menu to disable a route. The next free slot can
  be reused without shifting any existing routes.
- **Pitch Shifter** keeps the mode buttons and output in place. In **Pitch**,
  adjust the coarse and fine intervals. In **Tune Hz**, set the source and target
  frequencies. The graph shows the effective target and marks **limit** if the
  requested ratio falls outside 0.25× to 4×. **Shift Hz** adds the same frequency offset to each partial.
  Switching modes keeps the other settings. Inspect lists them all.
- **EQ** and **Dynamic EQ** match each band to its controls by color. Drag a node for
  frequency and gain, or hold Option to change Q. During playback, the **Channel out**,
  **Bus out** or **Master out** overlay shows the spectrum after the entire chain.
  Read it against the right dBFS scale. The left scale belongs to the response curve.
  The background uses overlapping frequency bands to keep narrow peaks legible.
  The response curve and draggable nodes follow your settings directly.
  **Filter** and **Nonlinear Filter** have the same output overlay.
- **Compressor** shades the soft knee and deviation from unity. Drag T for threshold
  and makeup, or hold Option to adjust the knee. With LFO depth at zero, **Gain reduction**
  previews how the gain smoother responds to a 0 dB detector step. Drag A or R along
  its own time ruler. **Output level** shows the slow average and held peak in
  dBFS after all inserts on the channel or bus. To measure an individual slot,
  place a live analyzer there.
- On wide panels **Saturator** places its curve and oversampling switches between
  Drive and Output. Click the setting you want. **Clipper** offers the same
  interaction for its two modes. Compact panels use a menu.
- **Noise** puts the filter point F on the response curve. Drag horizontally for cutoff
  and vertically for resonance. Switching off the main filter leaves low cut active.
- **Delay** shows up to eight stereo echoes before feedback filtering. Drag for stereo
  offset and feedback. In **Reverb**, drag the room handle for decay and damping.
  The adjacent graph shows the predicted time to decay by 60 dB across frequencies.
- **Tape** has a reel for Wow and one for Flutter. Drag them to change the amount.
  The outer indicators show those amounts. The hubs turn with playback at the
  selected 15 or 30 ips and hold their position while paused or bypassed.
  They stay still with Reduce Motion enabled. The traces show nominal modulation.
- **Sampler**, **Slicer** and **Convolver** show the selected file’s prepared waveform
  and duration. Slicer marks evenly spaced grid cuts. Click the strip to choose a file
  or drop audio onto it. In **Drumkit** and **Multisampler**, select a pad or key region
  to find its sample, including when the bank spans several pages.

### Reading a signal at an insert

Put an analyzer in the slot you want to inspect. Each receives stereo audio there.
Freeze holds the current display. Bypass stops new measurements.

- **Spectrum** averages the power of the two channels in Stereo mode, so
  opposite phases remain visible. Left/Right and Mid/Side show separate traces.
  Smoothing steadies the trace over time and reduces narrow dips between adjacent
  bands. Set it to zero to see each band directly. Peak readings always use
  the original FFT. Hold tracks peaks on the primary trace and falls
  by 7.5 dB per second. Hover for pitch, frequency and level before display tilt.
- **Oscilloscope** shows sample amplitudes against time or beats. In Trigger mode,
  drag the trigger level. Split L/R triggers on the left channel. Overlay L/R and
  Mid/Side trigger on the mid signal. Peak, RMS and DC describe the visible
  stereo samples before zoom. Hover to read both sample values.
- **Vectorscope** plots each stereo sample pair as a dot. Repeated hits brighten
  the same spot. The default Lissajous M/S view centers the cloud in a diamond.
  Left and right follow the two diagonal axes. Identical channels form a vertical
  line. Inverting one of them turns the line horizontal. Switch to XY L/R to
  plot L horizontally and R vertically.
  Persistence sets the fade time from 33 to 267 ms. Correlation, width and balance
  use the last 100 ms regardless of zoom or persistence. Correlation is blank
  when either channel is silent.
- **Spectrogram** shows 3.2, 6.4 or 12.8 seconds of captured audio. Each column
  retains peaks from overlapping analysis windows. Stereo averages channel power.
  Hover for a cell’s time,
  pitch and level before the display tilt.
- **Loudness** shows integrated, momentary and short-term loudness alongside
  true peak and crest factor. Crest compares sample peak to stereo RMS in the
  last complete 100 ms interval. Drag the reference line to set your LUFS target.
  Reset clears measurements for this instance and leaves the project untouched.

## Register a custom native layout

Built-ins, standalone `.oxp` packages, and raw dynamic libraries use the same declarative layout schema.
An `.oxp` package can bundle `ui/panel.json` directly (`oxitone oxp pack --ui ui/panel.json`), which
Preview and DAW load automatically whenever that `.oxp` is resolved; explicit `project.registerPluginUi()`
overrides any bundled layout for the same plugin ID/version:

```ts
import type { PluginUiManifest } from "oxitone";

const echoPanel: PluginUiManifest = {
  uiVersion: "1.0",
  pluginId: "oxitone.delay",
  pluginVersion: "1.0.0",
  title: "Echo",
  size: { width: 520, height: 320 },
  pages: [
    {
      id: "main",
      title: "Delay",
      groups: [
        {
          id: "echo",
          title: "Echo",
          columns: 2,
          controls: [
            { kind: "knob", parameter: "timeBeats", label: "Time" },
            { kind: "knob", parameter: "feedback", label: "Feedback" },
          ],
        },
      ],
    },
  ],
};
project.registerPluginUi(echoPanel);
```

The panel binds an exact plugin ID/version. All parameter IDs refer to the plugin
descriptor; host Mix/bypass are always supplied separately by the viewer. Re-registering
the same identity replaces its layout. This metadata is not saved in the musical
snapshot or portable project: register it in the executable Preview entry.

Supported controls are **knob**, horizontal **fader**, **toggle** (0/1 enum),
**readout**, **choice** (enum options with numeric value and label), and **envelope**
(attack/decay/sustain/release parameter IDs). Source visuals also include **oscillator**,
**subOscillator**, **filterResponse**, **lfoCurve** and **modulation**. Their bindings
declare the host's known cycle/filter/LFO semantics; they do not analyze arbitrary
third-party algorithms. Pages and groups have stable IDs.
Groups wrap across the window, with 1–6 columns inside each group. Labels and group
titles are customizable; colors follow the host's accessible semantic theme.

The host limits each panel to 8 pages, 16 groups per page, 32 controls per group and
256 controls overall. Layouts are at most 256 KiB, with at most 64 registrations /
2 MiB total. Window sizes range from 440×280 to 1200×900 logical points. Labels
are at most 64 UTF-16 units, IDs 128, with no control characters. The versioned
[JSON schema](../schemas/plugin-ui.schema.json) supports editor validation; the
viewer additionally validates descriptor bindings, unique IDs and total budgets.

See the real drum and gain dylib panels in
[plugins/panels.ts](../examples/drum-machine/src/plugins/panels.ts). They require no
additional DSP instance, UI library or JavaScript running inside GPUI.

## Watch and incomplete code

Keep layouts in a local static TS/JSON import for automatic watching. For external
npm packages or runtime-read files, add an explicit `--watch-path`.

A layout-only change updates existing windows while reusing the audio graph and
its instruments/effects. Stable page IDs preserve selection. A changed declared size
resizes a non-fullscreen window; unchanged sizes preserve manual resizing.
Successful musical changes compile and publish their parameters, Mix and layouts
together, preserving transport with the existing graph-swap semantics.

While code is building or contains syntax/runtime/native compilation errors, windows
show **Building / Last good** and retain their accepted data; playback continues on
the last valid graph. Execution is bounded by the runner's 10-second timeout.
A malformed layout produces a local **PluginUiInvalid** diagnostic, retains the last
compatible layout (or uses the default panel) and allows valid music to advance.
Recovery updates all windows; deleting a registration restores the default panel.

Effects follow stable instance identity. Reordering updates the displayed slot;
replacement or removal shows an unattached state. Escape/⌘W closes
only that window; closing the main window ends the session.

## Remaining extensions

This implementation renders declarative layouts directly in native GPUI. Arbitrary
AppKit/Metal views from a UI companion dylib, bitmap assets, custom shaders and
effective/live parameter telemetry are separate future extensions. VST3 plugins use
the isolated host and their vendor editor; these built-in graph controls do not
infer third-party DSP algorithms. Plugin ABI keeps audio DSP decoupled from native
view toolkits; declarative panels ship as `ui/panel.json` inside `.oxp` packages or
via `project.registerPluginUi`.

[The protocol and lifecycle specification](../.agents/docs/11-plugin-ui.md) tracks
those extensions. Run `node scripts/smoke/smoke-preview-panels.mjs` after building the
viewer, workspace and drum dylibs to exercise real multiwindow syntax/runtime/native
failures, invalid-layout fallback and recovery.

Run these native checks against the debug viewer. They use a simulated audio
sink, send pointer events and reopen saved projects to verify the edits.

```sh
node scripts/smoke/smoke-builtin-panels.mjs --edit-graph
node scripts/smoke/smoke-builtin-panels.mjs --edit-graph --light --narrow --only=tape
node scripts/smoke/smoke-builtin-panels.mjs --edit-synth
node scripts/smoke/smoke-builtin-panels.mjs --light --narrow --only=eq,dynamic-eq,isolator,multiband-transient,additive,drumkit,noise,wavetable
node scripts/smoke/smoke-builtin-panels.mjs --edit-synth --light --narrow
```

For the packaged app, run `pnpm smoke:daw-pages` to check eight instrument pages
at desktop, laptop and compact sizes.
Run `node scripts/smoke/smoke-builtin-panels.mjs --release --edit-panel` to exercise
routing, the second filter, LFO points, Clipper, Saturator and Pitch Shifter. Repeat with
`--light --narrow` to cover the compact menus. The separate
`node scripts/smoke/smoke-builtin-panels.mjs --release --resize` check steps through
all pages and groups at fourteen sizes, from 340 × 180 to 1160 × 772. It checks the
widest selector options and readouts at parameter limits and unit transitions.
