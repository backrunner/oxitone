#!/usr/bin/env node
import { help, usageFor } from "./help.js";
import { requireUnpacked } from "./source/archive/session.js";
import { checkExportDestination, exportSource, isSourceEntry } from "./source-export.js";
import process from "node:process";
import { createEngine, dispose, exportMidi, registerOxp, renderAudio } from "@oxitone/native";
import { engineOptionsSchema, OxitoneError } from "@oxitone/protocol";
import { loadInput } from "./input.js";
import { parseRenderArgs } from "./render-command.js";
import { resolveRenderTrack } from "./render-track.js";
import { assertSourceProjectCompatibility, cliPackageVersion } from "./source/files/project-compatibility.js";
import { resolveManifestOxpPlugins } from "./source/plugins/oxp-discovery.js";
import { maybeNotifyUpdateAvailable } from "./upgrade/notifier.js";
import { resolve, parse } from "node:path";

async function main(argv: string[]): Promise<void> {
  const [command, input, output] = argv;
  if (!command || command === "--help" || command === "-h") {
    console.log(help);
    return;
  }
  const syntax = usageFor(command);
  function usage(): never {
    console.error(syntax ?? `Unknown command ${JSON.stringify(command)}. Run 'oxitone --help'.`);
    process.exit(2);
  }
  if (syntax && argv.length === 2 && (input === "--help" || input === "-h")) {
    console.log(syntax);
    return;
  }
  if (command === "create") {
    const { runCreate } = await import("./project-cmd/create.js");
    await runCreate(argv.slice(1));
    return;
  }
  if (command === "init") {
    const { runInit } = await import("./project-cmd/init.js");
    await runInit(argv.slice(1));
    return;
  }
  if (command === "pack" || command === "unpack") {
    if (!input || input.startsWith("-")) usage();
    const destination = output === "-o" || output === "--out" ? argv[3] : output;
    if (
      (output !== undefined && (!destination || destination.startsWith("-"))) ||
      argv.length > (output === "-o" || output === "--out" ? 4 : 3)
    )
      usage();
    const { packProject, unpackProject } = await import("./source/index.js");
    const path = await (command === "pack" ? packProject : unpackProject)(input, destination);
    console.log(path);
    return;
  }
  maybeNotifyUpdateAvailable(command);
  if (command === "--version" || command === "-v") {
    console.log(`oxitone ${cliPackageVersion()}`);
    return;
  }
  if (command === "upgrade") {
    const { runUpgradeCommand } = await import("./upgrade/command.js");
    await runUpgradeCommand(argv.slice(1));
    return;
  }
  if (command === "project") {
    const { runProjectCommand } = await import("./project-cmd/command.js");
    await runProjectCommand(argv.slice(1));
    return;
  }
  if (command === "import") {
    const { runImportCommand } = await import("./import.js");
    await runImportCommand(argv.slice(1));
    return;
  }
  if (command === "oxp") {
    const { runOxpCommand } = await import("./oxp.js");
    await runOxpCommand(argv.slice(1));
    return;
  }
  if (command === "soundpacks") {
    const { runSoundpacksCommand } = await import("./soundpacks.js");
    await runSoundpacksCommand(argv.slice(1));
    return;
  }
  if (command === "inspect") {
    const { runInspection } = await import("./inspection/command.js");
    await runInspection(argv.slice(1));
    return;
  }
  if (command === "build") {
    if (!input || input.startsWith("-")) usage();
    requireUnpacked(input, "build");
    const { resolveSourceProject } = await import("./source/files/project-config.js");
    const resolved = await resolveSourceProject(input);
    assertSourceProjectCompatibility(resolved.projectRoot, resolved.config);
    let destination = resolve(`${parse(resolved.entry).name}.mjs`),
      watch = false;
    for (let i = 2; i < argv.length; i++) {
      if (argv[i] === "--watch") watch = true;
      else if (argv[i] === "-o" || argv[i] === "--out") {
        const path = argv[++i];
        if (!path || path.startsWith("-")) usage();
        destination = resolve(path);
      } else usage();
    }
    const { bundleProject } = await import("./bundle.js");
    await bundleProject(resolved.entry, destination, watch, resolved.projectRoot);
    return;
  }
  if (command === "preview" || command === "daw") {
    if (!input || input.startsWith("-")) usage();
    const { launchPreview, parsePreviewArgs } = await import("./preview/launch.js");
    const { entry, options } = parsePreviewArgs(argv.slice(1));
    await launchPreview(entry, { ...options, edit: command === "daw" });
    return;
  }
  if (command === "doctor") {
    const { runDoctorCommand } = await import("./doctor.js");
    await runDoctorCommand(argv.slice(1));
    return;
  }
  if (command === "render") {
    const { input, options } = await parseRenderArgs(argv, usage);
    if (options.ifExists !== "number") await checkExportDestination(input, options.path);
    if (isSourceEntry(input)) return exportSource(input, options);
    const project = await loadInput(input);
    const manifestOxp = await resolveManifestOxpPlugins(project.assetBaseDir, undefined, project.snapshot);
    const engine = createEngine(
      engineOptionsSchema.parse({
        ...(manifestOxp.policy ? { allowPlugins: manifestOxp.policy } : {}),
        ...(manifestOxp.loadBuiltins !== undefined ? { loadBuiltins: manifestOxp.loadBuiltins } : {}),
      }),
    );
    try {
      for (const oxp of manifestOxp.oxpPlugins) registerOxp(engine, oxp);
      options.assetBaseDir = project.assetBaseDir;
      console.log(
        JSON.stringify(renderAudio(engine, project.snapshot, resolveRenderTrack(project.snapshot, options)), null, 2),
      );
    } finally {
      dispose(engine);
    }
    return;
  }
  if (command === "export-midi" && input && output && argv.length === 3) {
    if (input.startsWith("-") || output.startsWith("-")) usage();
    await checkExportDestination(input, output);
    if (isSourceEntry(input)) return exportSource(input, { midi: output });
    const project = await loadInput(input);
    const engine = createEngine();
    try {
      console.log(JSON.stringify(exportMidi(engine, project.snapshot, { path: output }), null, 2));
    } finally {
      dispose(engine);
    }
    return;
  }
  usage();
}

main(process.argv.slice(2)).catch((error: unknown) => {
  console.error(
    JSON.stringify(
      OxitoneError.isOxitoneError(error)
        ? { code: error.code, message: error.message, details: error.details }
        : { message: error instanceof Error ? error.message : String(error) },
    ),
  );
  process.exitCode = 1;
});
