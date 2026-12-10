import { mkdir, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { currentTargetId, defaultBinaryFilename } from "@oxitone/oxp";
import {
  ErrorCode,
  OxitoneError,
  pluginIdSchema,
  pluginManifestSchema,
  pluginUiManifestSchema,
} from "@oxitone/protocol";
import { cEffectSource, rustEffectSource, rustInstrumentSource } from "./oxp-init-templates.js";

/** Scaffold a compiling ABI 1.0 plugin project + declarative UI + `oxp-pack.json`. */
export async function cmdInit(args: string[], usage: () => never): Promise<void> {
  const pluginId = args[0];
  if (!pluginId || pluginId.startsWith("-")) usage();
  const parsedId = pluginIdSchema.safeParse(pluginId);
  if (!parsedId.success) {
    throw new OxitoneError(ErrorCode.InvalidProject, `invalid pluginId ${JSON.stringify(pluginId)}`);
  }
  if (pluginId.startsWith("oxitone.")) {
    throw new OxitoneError(ErrorCode.InvalidProject, "third-party plugins cannot use reserved oxitone.* namespace");
  }
  let dir: string | undefined;
  let lang: "rust" | "c" = "rust";
  let kind: "instrument" | "effect" = "effect";
  let displayName: string | undefined;
  let vendor = "Vendor";
  let license = "MIT";
  for (let i = 1; i < args.length; i++) {
    const a = args[i]!;
    if (a === "--dir" || a === "-o") dir = args[++i];
    else if (a === "--lang") {
      const v = args[++i];
      if (v !== "rust" && v !== "c") usage();
      lang = v;
    } else if (a === "--kind") {
      const v = args[++i];
      if (v !== "instrument" && v !== "effect") usage();
      kind = v;
    } else if (a === "--name") displayName = args[++i];
    else if (a === "--vendor") vendor = args[++i] ?? usage();
    else if (a === "--license") license = args[++i] ?? usage();
    else usage();
  }
  if (lang === "c" && kind === "instrument") {
    throw new OxitoneError(
      ErrorCode.InvalidProject,
      "C template currently scaffolds effect plugins; use --lang rust for instruments",
    );
  }
  const crateName = pluginId
    .replace(/[^a-z0-9]+/gi, "_")
    .replace(/^_+|_+$/g, "")
    .toLowerCase();
  const outDir = resolve(dir ?? pluginId.replace(/\./g, "-"));
  try {
    await stat(outDir);
    throw new OxitoneError(ErrorCode.InvalidProject, `target directory already exists: ${outDir}`);
  } catch (err) {
    if ((err as NodeJS.ErrnoException)?.code !== "ENOENT") throw err;
  }
  const name = displayName ?? pluginId;
  const target = currentTargetId();
  const binaryFile = defaultBinaryFilename(crateName, target);
  await mkdir(join(outDir, "src"), { recursive: true });
  await mkdir(join(outDir, "ui"), { recursive: true });

  const paramId = kind === "instrument" ? "level" : "gain";
  const manifest = pluginManifestSchema.parse({
    abiMajor: 1,
    abiMinor: 0,
    pluginId,
    pluginVersion: "1.0.0",
    minHostVersion: "0.1.0",
    kind,
    inputLayout: kind === "instrument" ? "none" : "stereo",
    outputLayout: "stereo",
    sidechainInput: false,
    reportsTail: false,
    ...(kind === "instrument" ? { maxPolyphony: 1 } : {}),
    parameters: [
      kind === "instrument"
        ? {
            id: "level",
            label: "Level",
            unit: "normalized",
            min: 0,
            max: 1,
            default: 0.5,
            smoothing: "none",
            rate: "control",
            automation: true,
            mapping: "linear",
          }
        : {
            id: "gain",
            label: "Gain",
            unit: "db",
            min: -24,
            max: 24,
            default: 0,
            smoothing: "one-pole",
            rate: "control",
            automation: true,
            mapping: "linear",
          },
    ],
  });
  const panel = pluginUiManifestSchema.parse({
    uiVersion: "1.0",
    pluginId,
    pluginVersion: "1.0.0",
    title: name.slice(0, 64),
    size: { width: 440, height: 280 },
    pages: [
      {
        id: "main",
        title: "Main",
        groups: [
          {
            id: "controls",
            title: "Controls",
            columns: 1,
            controls: [{ kind: "knob", parameter: paramId, label: kind === "instrument" ? "Level" : "Gain" }],
          },
        ],
      },
    ],
  });
  const packConfig = {
    manifest: "manifest.json",
    out: `${pluginId}.oxp`,
    format: "solid",
    displayName: name,
    vendor,
    license,
    ui: "ui/panel.json",
    targets: {
      [target]: lang === "rust" ? `target/release/${binaryFile}` : `build/${binaryFile}`,
    },
  };
  const created: string[] = ["manifest.json", "ui/panel.json", "oxp-pack.json", "README.md"];
  await writeFile(join(outDir, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  await writeFile(join(outDir, "ui", "panel.json"), `${JSON.stringify(panel, null, 2)}\n`, "utf8");
  await writeFile(join(outDir, "oxp-pack.json"), `${JSON.stringify(packConfig, null, 2)}\n`, "utf8");
  if (lang === "rust") {
    const cargoToml = `[package]\nname = ${JSON.stringify(crateName)}\nversion = "1.0.0"\nedition = "2021"\n\n[lib]\ncrate-type = ["cdylib"]\n\n[dependencies]\noxitone-plugin = "0.1"\n`;
    await writeFile(join(outDir, "Cargo.toml"), cargoToml, "utf8");
    await writeFile(
      join(outDir, "src", "lib.rs"),
      kind === "instrument" ? rustInstrumentSource(pluginId) : rustEffectSource(pluginId),
      "utf8",
    );
    created.push("Cargo.toml", "src/lib.rs");
  } else {
    await writeFile(join(outDir, "src", "plugin.c"), cEffectSource(pluginId), "utf8");
    created.push("src/plugin.c");
  }
  const buildHint =
    lang === "rust"
      ? `cargo build --release\noxitone oxp pack --config oxp-pack.json`
      : `mkdir -p build && cc -shared -fPIC -O2 -I<oxitone>/include src/plugin.c -o build/${binaryFile}\noxitone oxp pack --config oxp-pack.json`;
  await writeFile(
    join(outDir, "README.md"),
    `# ${name} (${pluginId})\n\n## Build & Pack (.oxp)\n\n\`\`\`sh\n${buildHint}\n\`\`\`\n`,
    "utf8",
  );
  console.log(JSON.stringify({ directory: outDir, pluginId, lang, kind, files: created.sort() }, null, 2));
}
