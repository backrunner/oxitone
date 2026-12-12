#!/usr/bin/env node
import { readFileSync } from "node:fs";
import process from "node:process";
import { createEngine, dispose, exportMidi, registerOxp, renderAudio } from "@oxitone/native";
import { engineOptionsSchema, OxitoneError } from "@oxitone/protocol";
import { loadInput } from "./input.js";
import { parseRenderArgs } from "./render-command.js";
import { assertSourceProjectCompatibility } from "./source/files/project-compatibility.js";
import { resolveManifestOxpPlugins } from "./source/plugins/oxp-discovery.js";
import { maybeNotifyUpdateAvailable } from "./upgrade/notifier.js";
import { resolve, parse } from "node:path";

function cliVersion(): string {
  const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")) as { version?: string };
  return pkg.version ?? "0.0.0";
}

function usage(): never {
  console.error(
    "Usage: oxitone [--version] | oxitone upgrade [--check] [--rollback] | oxitone project <check|upgrade> [path] | oxitone import [flp|auto] <input> -o <dir> [--format ts|snapshot|both] | oxitone inspect <project> <directory> [--help] | oxitone doctor [--project <path>] | oxitone oxp <init|pack|convert|inspect|verify|list|install|typegen> | oxitone soundpacks <list|install|verify> | oxitone <render|export-midi> <snapshot.json|project-directory> <output> [render options] | oxitone build <entry.ts> [-o project.mjs] [--watch] | oxitone <daw|preview> <entry.ts> [--no-watch] [--viewer path]",
  );
  process.exit(2);
}

async function main(argv: string[]): Promise<void> {
  const [command, input, output] = argv;
  if (!command) usage();
  maybeNotifyUpdateAvailable(command);
  if (command === "--version" || command === "-v") {
    console.log(`oxitone ${cliVersion()}`);
    return;
  }
  if (command === "--help" || command === "-h") {
    console.log(
      "Oxitone: --version · upgrade [--check] [--rollback] · project <check|upgrade> [path] · import [flp|auto] <input> -o <dir> · inspect <project> <directory> (inspect --help for ranges and taps) · oxp <init|pack|convert|inspect|verify|list|install|typegen> · daw <entry.ts> [--no-watch] [--viewer path] · build <entry.ts> [-o project.mjs] [--watch] · preview <entry.ts|project.mjs> [--no-watch] [--watch-path path] [--viewer path] · render <project> <wav> · export-midi <project> <mid> · soundpacks <list|install|verify> · doctor [--project <path>]",
    );
    return;
  }
  if (command === "upgrade") {
    const { runUpgradeCommand } = await import("./upgrade/command.js");
    await runUpgradeCommand(argv.slice(1));
    return;
  }
  if (command === "project") {
    const { runProjectCommand } = await import("./project-cmd/upgrade.js");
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
  if (command === "render" && input && output) {
    const project = await loadInput(input);
    const manifestOxp = await resolveManifestOxpPlugins(project.assetBaseDir);
    const engine = createEngine(
      engineOptionsSchema.parse({
        ...(manifestOxp.policy ? { allowPlugins: manifestOxp.policy } : {}),
        ...(manifestOxp.loadBuiltins !== undefined ? { loadBuiltins: manifestOxp.loadBuiltins } : {}),
      }),
    );
    try {
      for (const oxp of manifestOxp.oxpPlugins) registerOxp(engine, oxp);
      const options = parseRenderArgs(argv, project.assetBaseDir, usage);
      console.log(JSON.stringify(renderAudio(engine, project.snapshot, options), null, 2));
    } finally {
      dispose(engine);
    }
    return;
  }
  if (command === "export-midi" && input && output && argv.length === 3) {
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
