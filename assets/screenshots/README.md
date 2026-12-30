# Oxitone on macOS

The two workspace views and the Wavetable detail are native GPUI window captures
of [Glass Harbor](../../apps/preview/demo/song.ts), an editable, eight-track
demo included in Oxitone.app. The README follows the reader's color scheme.

On macOS, run these commands from the repository root with screen capture
permission and a display large enough for a 1440 × 920 window.

```sh
pnpm install --frozen-lockfile
pnpm build:daw
pnpm smoke:daw-app
```

For a complete demo kit, use `pnpm demo:daw` in place of the last command. It runs
the checks, rejects playback captures with underruns, faults or diagnostics and
creates `target/daw-review/release/Glass Harbor Demo.zip`. The ZIP contains the
editable song and a second project with five meters on Master. It includes eight
native views of the original session, five analyzer views, a WAV and the MIDI tracks.
The builder compares both projects' audio and MIDI byte for byte.

The smoke test relocates the signed app, creates independent copies of the
bundled project, and plays from the Open water marker through a simulated
audio sink. The playhead and meters use the running engine. No system audio
device is opened. An offline render is a separate way to hear the arrangement.

Review the playback log for faults, underruns and diagnostics, then inspect
the full-size PNGs before refreshing these files. Copy only clean captures
without overlays or manual retouching.

```sh
cp target/daw-review/release/studio.png assets/screenshots/preview-dark.png
cp target/daw-review/release/studio-light.png assets/screenshots/preview-light.png
cp target/daw-review/release/wavetable.png assets/screenshots/wavetable.png
```

The same run captures the welcome screen, EQ, tape, reverb, delay and a
1060 × 720 interaction test. These remain in the local review directory.

## Device gallery

After `pnpm build:daw`, run `pnpm gallery:daw` with the same screen capture permission.
Unzip `target/daw-review/release/Oxitone Panels.zip` and open `index.html` locally.
Use the arrow keys to browse, press / to search, or select a device on a phone.
Select either image to see the original window at full resolution.

The link below the images downloads the editable `.oxi` from `examples/`.
Every pair was captured from that project. Only open trusted projects in Oxitone.
The sampler, drum kit, slicer and convolver examples include their own sounds.
The five analyzers
capture playback through the simulated sink. Each device has two original captures,
a dark wide panel and a light 440 × 540 panel inside the same size DAW window.
Every default page and all 114 compact control groups must fit without scrolling.
Run `pnpm smoke:daw-laptop` to check the 52 devices and 24 group selections
in a 1060 × 720 workspace. Run `pnpm smoke:daw-pages` for the eight additional
instrument pages at all three sizes. The compact layout has another 25 groups.
Use `pnpm smoke:daw-themes` for the reverse pairing of light desktop and dark
440 × 540 panels. It checks the same controls and live analyzers in 104 additional
native windows. The gallery keeps its original two views per device.
For the direct-edit checks, run
`node scripts/smoke/smoke-builtin-panels.mjs --release --edit-graph`.
Repeat with `--light --narrow`. Use `--bank` instead of `--edit-graph`
to check the 24-slot Drumkit and Multisampler fixtures.

To rebuild only the HTML and ZIP from local captures, logs and projects, run
`node scripts/smoke/panels/gallery.mjs --from-captures`. Recapture after any change
to the app or the projects.

Use `pnpm smoke:gallery` to extract a fresh copy, compare the PNGs and both sets of
original projects, and check navigation and local links offline at 320 to 1440 pixels.
Set `OXITONE_CHROME_PATH` to a local Chrome executable if Playwright has no browser installed.
