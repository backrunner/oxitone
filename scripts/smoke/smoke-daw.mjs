import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";
import { ProjectDocument } from "../../packages/cli/dist/source/index.js";
import { dawCodeFixture } from "./daw-code-fixture.mjs";
import { dawPluginFixture } from "./daw-plugin-fixture.mjs";
import { dawSampleFixture } from "./daw-sample-fixture.mjs";

const root = await mkdtemp(join(tmpdir(), "oxitone-daw-smoke-"));
const profile = process.argv.includes("--release") ? "release" : "debug";
const viewer = resolve("target", profile, "Oxitone Preview.app");
const automation = !!process.env.OXITONE_PREVIEW_CAPTURE_AUTOMATION;
const configuration = !!process.env.OXITONE_PREVIEW_CAPTURE_CONFIGURATION;
const patterns = !!process.env.OXITONE_PREVIEW_CAPTURE_PATTERNS;
const routing = process.env.OXITONE_PREVIEW_CAPTURE_INSERTS === "routing";
const longChain = process.env.OXITONE_PREVIEW_CAPTURE_INSERTS === "long";
const output = resolve(
  process.env.OXITONE_PREVIEW_CAPTURE_OUTPUT ??
    (process.env.OXITONE_PREVIEW_CAPTURE_UI_REVIEW
      ? "target/daw-ui-review.png"
      : configuration
        ? "target/daw-configuration.png"
        : automation
          ? "target/daw-automation.png"
          : patterns
            ? "target/daw-patterns.png"
            : process.env.OXITONE_PREVIEW_CAPTURE_MANAGER
              ? "target/daw-plugins.png"
              : "target/daw-edit.png"),
);
try {
  await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
  await symlink(
    fileURLToPath(new URL("../../packages/core", import.meta.url)),
    join(root, "node_modules/@oxitone/core"),
    "dir",
  );
  const entry = join(root, "song.ts");
  const customRate = process.env.OXITONE_PREVIEW_CAPTURE_EXPORT === "flac-custom" ? ", sampleRate: 96001" : "";
  await writeFile(
    entry,
    `import { Project, chord, wavetable } from '@oxitone/core';
const phrase = chord(60, 'major');
const project = new Project({ name: 'Untitled'${customRate} });
const keys = project.addChannel({ name: 'Keys', instrument: wavetable({ oscA: { wave: 'triangle' } }) });
project.addTrack('Shared phrase').use(keys).add(phrase).at({ bar: 1 });
project.addTrack('Second placement').use(keys).add(phrase).at({ bar: 2 });
export default project;
`,
  );
  if (process.env.OXITONE_PREVIEW_CAPTURE_EDITING)
    await writeFile(
      entry,
      (await readFile(entry, "utf8")).replace("chord(60, 'major')", "chord(60, 'major', { lengthBeats: 8 })"),
    );
  if (automation)
    await writeFile(
      entry,
      (await readFile(entry, "utf8"))
        .replace("{ Project, chord, wavetable }", "{ Project, chord, wavetable, createAutomationNamespace }")
        .replace(
          "export default project;",
          "const motion = createAutomationNamespace().sine({ periodBeats: 4 });\nkeys.automate('level', motion); keys.automate('pan', motion);\nexport default project;",
        ),
    );
  if (routing) {
    const buses = Array.from({ length: 8 }, (_, i) => "project.addMixerChannel({ name: 'Return " + (i + 1) + "' });");
    await writeFile(
      entry,
      (await readFile(entry, "utf8")).replace(
        "export default project;",
        [...buses, "export default project;"].join("\n"),
      ),
    );
  } else if (longChain) {
    const effects = ["eq", "delay", "reverb", "chorus", "compressor", "saturator", "clipper", "multiband-dynamics"];
    const chain = Array.from({ length: 24 }, (_, index) => ({
      pluginId: `oxitone.${effects[index % effects.length]}`,
      pluginVersion: "1.0.0",
      parameters: {},
      mix: (10 - (index % 6)) / 10,
      bypass: index % 5 === 2,
    }));
    await writeFile(
      entry,
      (await readFile(entry, "utf8"))
        .replace("name: 'Keys'", `name: 'Keys', effectChain: ${JSON.stringify(chain)}`)
        .replace(
          "export default project;",
          ["Bass", "Pluck", "Lead", "Pad", "Percussion", "Arp", "Strings", "Chords"]
            .map(
              (name, i) =>
                `project.addChannel({ name: '${name}', instrument: wavetable({}), effectChain: ${JSON.stringify(chain.slice(i, i + (i % 5)))} });`,
            )
            .join("\n") + "\nexport default project;",
        ),
    );
  } else if (process.env.OXITONE_PREVIEW_CAPTURE_INSERTS)
    await writeFile(
      entry,
      (await readFile(entry, "utf8")).replace(
        "instrument: wavetable({ oscA: { wave: 'triangle' } })",
        "instrument: wavetable({ oscA: { wave: 'triangle' } }), effectChain: [{ pluginId: 'oxitone.multiband-dynamics', pluginVersion: '1.0.0', parameters: {} }, { pluginId: 'oxitone.delay', pluginVersion: '1.0.0', parameters: {}, mix: 0.35 }, { pluginId: 'oxitone.reverb', pluginVersion: '1.0.0', parameters: {}, mix: 0.6, bypass: true }]",
      ),
    );
  const checkCodeFiles = process.env.OXITONE_PREVIEW_CAPTURE_CODE ? await dawCodeFixture(root) : undefined;
  const checkPluginFiles = configuration ? await dawPluginFixture(root, entry) : undefined;
  if (process.env.OXITONE_PREVIEW_CAPTURE_SAMPLES) await dawSampleFixture(root, entry);
  // An explicit abort remains a failure even if the CLI handles SIGTERM and exits with status 0.
  const deadline = AbortSignal.timeout(150_000);
  const result = await promisify(execFile)(
    process.execPath,
    ["packages/cli/dist/index.js", "daw", entry, "--viewer", viewer],
    {
      env: {
        ...process.env,
        OXITONE_PREVIEW_SIMULATED: "1",
        OXITONE_PREVIEW_CAPTURE: output,
        OXITONE_PREVIEW_CAPTURE_DAW: "1",
      },
      signal: deadline,
      maxBuffer: 1024 * 1024,
    },
  );
  await writeFile(
    process.env.OXITONE_PREVIEW_CAPTURE_OUTPUT
      ? `${output}.log`
      : configuration
        ? "target/daw-configuration-smoke.log"
        : automation
          ? "target/daw-automation-smoke.log"
          : patterns
            ? "target/daw-patterns-smoke.log"
            : process.env.OXITONE_PREVIEW_CAPTURE_MANAGER
              ? "target/daw-manager-smoke.log"
              : "target/daw-smoke.log",
    result.stderr,
  );
  if (!result.stderr.includes("DAW smoke passed:") || !result.stderr.includes("Preview capture saved"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_UI_REVIEW && !result.stderr.includes("UI review smoke passed:"))
    throw new Error(result.stderr);
  if (automation && !result.stderr.includes("Automation smoke passed:")) throw new Error(result.stderr);
  if (configuration && !result.stderr.includes("Configuration smoke passed:")) throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_VST3 && !result.stderr.includes("VST3 GUI smoke passed:"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_VST3_PRESET && !result.stderr.includes("VST3 files smoke passed:"))
    throw new Error(result.stderr);
  if (patterns && !result.stderr.includes("Pattern browser smoke passed:")) throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_EDITING && !result.stderr.includes("Editing smoke passed:"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_EDITING && !automation && !result.stderr.includes("Piano smoke passed:"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_CONTROLS && !result.stderr.includes("Controls smoke passed:"))
    throw new Error(result.stderr);
  if (longChain && !result.stderr.includes("Long chain smoke passed:")) throw new Error(result.stderr);
  if (routing && !result.stderr.includes("Routing picker smoke passed:")) throw new Error(result.stderr);
  if (
    !longChain &&
    !routing &&
    process.env.OXITONE_PREVIEW_CAPTURE_INSERTS &&
    !result.stderr.includes("Insert rack smoke passed:")
  )
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_VIEW_MENU && !result.stderr.includes("View menu smoke passed:"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_STUDIO && !result.stderr.includes("Studio chrome smoke passed:"))
    throw new Error(result.stderr);
  if (process.env.OXITONE_PREVIEW_CAPTURE_CODE && !result.stderr.includes("Code editor smoke passed:"))
    throw new Error(result.stderr);
  const exported = process.env.OXITONE_PREVIEW_CAPTURE_EXPORT;
  if (exported && !result.stderr.includes(`Audio export smoke passed for ${exported} at `))
    throw new Error(result.stderr);
  const bounced = process.env.OXITONE_PREVIEW_CAPTURE_BOUNCE;
  if (bounced && !result.stderr.includes("Bounce smoke passed")) throw new Error(result.stderr);
  await checkCodeFiles?.();
  await checkPluginFiles?.();
  if (process.env.OXITONE_PREVIEW_CAPTURE_SAMPLES && !result.stderr.includes("Sample browser smoke passed:"))
    throw new Error(result.stderr);
  const saved = await readFile(entry, "utf8");
  if (
    process.env.OXITONE_PREVIEW_CAPTURE_CODE &&
    (!saved.includes("// typed in the DAW editor") || !saved.includes("133"))
  )
    throw new Error("Embedded editor text and DAW tempo were not saved together");
  if (process.env.OXITONE_PREVIEW_CAPTURE_UI_REVIEW && !saved.includes("// UI close review"))
    throw new Error("Save & close did not publish the latest draft");
  if (!saved.includes(".edit(") || saved.includes("__oxitone_project_") || /requestId|sessionId/.test(saved))
    throw new Error("invalid persisted source");
  const reopened = await ProjectDocument.open({ entry });
  try {
    const snapshot = reopened.frame?.snapshot;
    if (
      exported === "wav" &&
      (!result.stderr.includes("Export source smoke passed:") ||
        snapshot?.name !== "Revised" ||
        snapshot.sampleRate !== 96000)
    )
      throw new Error("The corrected export draft did not survive Save and reopen");
    if (bounced) {
      const original = snapshot?.tracks.find((track) => track.name === "Shared phrase");
      const audio = snapshot?.tracks.find((track) => track.name === "Shared phrase (bounced)");
      if (original?.enabled !== false || audio?.sampleClipIds.length !== 1 || snapshot.samples.length !== 1)
        throw new Error("The bounced track did not survive Save and reopen");
    }
    if (process.env.OXITONE_PREVIEW_CAPTURE_INSERTS === "1") {
      const chain = snapshot?.channels.find((channel) => channel.name === "Keys")?.effectChain;
      const automation = snapshot?.automation.find(
        (lane) => lane.target.entityId === chain?.[0]?.instanceId && lane.target.parameterId === "mix",
      );
      if (chain?.length !== 4 || !chain[1]?.bypass || !chain[2]?.bypass || !automation)
        throw new Error("Effect chain edits and mix automation did not survive source reopen");
    }
    if (routing) {
      const bus = snapshot?.mixerChannels.find((b) => b.id === snapshot?.channels[0]?.mixerChannelId);
      const destination = snapshot?.mixerChannels.filter((b) => b.id !== "mix_master" && b.id !== bus?.id).at(-1);
      if (
        !bus ||
        !destination ||
        bus.sends.length !== 1 ||
        bus.sends[0].destinationId !== destination.id ||
        bus.sends[0].ratio !== 1 ||
        bus.sends[0].preFader ||
        bus.sends[0].sidechain
      )
        throw new Error("Routing picker failed to persist the channel output and seventh available send");
    }
    if (longChain) {
      const chain = snapshot?.channels.find((channel) => channel.name === "Keys")?.effectChain;
      if (
        chain?.length !== 24 ||
        chain[9].pluginId !== "oxitone.reverb" ||
        !chain.slice(10).some((fx) => fx.pluginId === "oxitone.delay" && fx.bypass && Object.keys(fx.parameters).length)
      )
        throw new Error("Long chain edits did not survive source reopen");
    }
    if (
      process.env.OXITONE_VST3_PRESET &&
      (snapshot?.samples.length !== 1 ||
        snapshot?.sampleClips.length !== 1 ||
        !snapshot?.tracks.some((track) => track.name === "VST3 print") ||
        !saved.includes(".importAudio("))
    )
      throw new Error("Frozen VST3 audio did not survive source reopen");
    if (
      process.env.OXITONE_PREVIEW_CAPTURE_CONTROLS &&
      (snapshot?.channels[0]?.level <= 1 ||
        snapshot?.channels[0]?.pan !== 0.25 ||
        !snapshot?.channels[0]?.mute ||
        snapshot?.tempoMap[0]?.bpm !== 132)
    )
      throw new Error("DAW controls did not survive source reopen");
    if (
      process.env.OXITONE_PREVIEW_CAPTURE_CONTROLS &&
      (!snapshot?.tracks[0]?.mute ||
        !snapshot?.tracks[0]?.solo ||
        snapshot?.tracks[1]?.mute ||
        snapshot?.tracks[1]?.solo)
    )
      throw new Error("Track M/S did not survive source reopen independently");
    const selected = snapshot?.patterns.find((pattern) => pattern.id === snapshot.patternClips[0]?.patternId);
    const shared = snapshot?.patterns.find((pattern) => pattern.id === snapshot.patternClips[1]?.patternId);
    if (
      process.env.OXITONE_PREVIEW_CAPTURE_EDITING &&
      !automation &&
      (selected?.lengthBeats.numerator / selected?.lengthBeats.denominator !== 21 ||
        !selected?.notes.some((note) => note.start.numerator / note.start.denominator === 20) ||
        !selected?.notes.some((note) => note.velocity > 0.9) ||
        !selected?.notes.some((note) => note.velocity < 0.4))
    ) {
      throw new Error("velocity drawing and phrase extension did not survive source reopen");
    }
    if (
      reopened.view.status !== "ready" ||
      !selected?.notes.some((note) => note.pitch === 61 && note.start.numerator / note.start.denominator === 0.25) ||
      !shared?.notes.some((note) => note.pitch === 60 && note.start.numerator === 0)
    ) {
      throw new Error("saved GPUI edit did not survive a fresh project process");
    }
    if (
      automation &&
      (snapshot.automation[0]?.source.kind !== "replaceRange" || snapshot.automation[1]?.source.kind !== "wave")
    )
      throw new Error("automation range did not survive source reopen");
    if (
      configuration &&
      (snapshot.channels[0]?.effectChain[0]?.parameters.gain !== 0.9 ||
        snapshot.channels[1]?.effectChain[1]?.parameters.gain !== 0.4 ||
        snapshot.automation.at(-1)?.target.entityId !== snapshot.channels[0]?.effectChain[1]?.instanceId ||
        /instanceId|ins_[a-f0-9]/.test(saved))
    )
      throw new Error("plugin configuration, order or typed binding did not survive source reopen");
  } finally {
    reopened.close();
  }
  console.log(`DAW smoke passed; source saved and reopened; capture ${output}; simulated audio only`);
} finally {
  await rm(root, { recursive: true, force: true });
}
