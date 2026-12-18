import { existsSync } from "node:fs";
import { lstat, mkdir, mkdtemp, open, readdir, realpath, rm, rmdir, unlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { ErrorCode, OxitoneError, SOURCE_PROJECT_FORMAT_VERSION } from "@oxitone/protocol";
import { cliPackageVersion } from "../source/files/project-compatibility.js";
import { isOxi } from "../source/archive/format.js";
import { packProject } from "../source/archive/pack.js";

const entry = "src/song.ts";
const song = `import { Pattern, Project, wavetable } from "oxitone";

const project = new Project({ name: "First light", seed: 42 });
project.setTempo(120);

const keys = project.addChannel({
  name: "Keys",
  level: 0.5,
  instrument: wavetable({
    oscA: { wave: "triangle" },
    amp: { attack: 0.01, decay: 0.15, sustain: 0.5, release: 0.15 },
  }),
});

const melody = new Pattern({
  lengthBeats: 4,
  notes: [
    { pitch: 60, start: 0, duration: 0.75, velocity: 0.8 },
    { pitch: 67, start: 1, duration: 0.5, velocity: 0.7 },
    { pitch: 69, start: 1.5, duration: 0.5, velocity: 0.6 },
    { pitch: 64, start: 2, duration: 1.75, velocity: 0.75 },
  ],
});

project.addTrack("Melody").use(keys).add(melody).at({ bar: 1 });
export default project;
`;

function json(value: unknown): string {
  return JSON.stringify(value, null, 2) + "\n";
}

function hasParentWorkspace(root: string): boolean {
  for (let parent = dirname(root); ; parent = dirname(parent)) {
    if (existsSync(join(parent, "pnpm-workspace.yaml"))) return true;
    if (dirname(parent) === parent) return false;
  }
}

async function starterFiles(root: string, title?: string): Promise<Record<string, string>> {
  const versionRange = "^" + cliPackageVersion();
  const name = (title ?? basename(root))
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "")
    .slice(0, 100);
  const files: Record<string, string> = {
    "package.json": json({
      name: name || "oxitone-song",
      private: true,
      type: "module",
      scripts: {
        check: "oxitone project check .",
        daw: "oxitone daw .",
        render: "oxitone render src/song.ts song.wav",
        midi: "oxitone export-midi src/song.ts song.mid",
      },
      dependencies: { oxitone: versionRange },
      devDependencies: { "@oxitone/cli": versionRange },
    }),
    "tsconfig.json": json({
      compilerOptions: { target: "ES2022", module: "NodeNext", strict: true, skipLibCheck: true, noEmit: true },
      include: ["src"],
    }),
    ".gitignore": "node_modules/\n/song.wav\n/song.mid\n/song.mjs\n",
    [entry]: title ? song.replace('"First light"', () => JSON.stringify(title)) : song,
    "oxitone.json": json({
      formatVersion: SOURCE_PROJECT_FORMAT_VERSION,
      oxitone: versionRange,
      entry,
      sourceRoots: ["src"],
    }),
  };
  // pnpm 12 needs an explicit decision. The platform package provides esbuild's binary.
  if (!hasParentWorkspace(await realpath(root))) files["pnpm-workspace.yaml"] = "allowBuilds:\n  esbuild: false\n";
  return files;
}

async function createStarter(root: string, title?: string): Promise<void> {
  const created = await mkdir(root, { recursive: true });
  if (!(await lstat(root)).isDirectory() || (await readdir(root)).some((item) => item !== ".git")) {
    throw new OxitoneError(ErrorCode.InvalidProject, `Choose a new or empty directory. No files changed in ${root}`);
  }
  const src = join(root, "src");
  await mkdir(src);
  const written: string[] = [];
  try {
    for (const [relative, text] of Object.entries(await starterFiles(root, title))) {
      const path = join(root, relative);
      const handle = await open(path, "wx");
      written.push(path);
      try {
        await handle.writeFile(text);
      } finally {
        await handle.close();
      }
    }
  } catch (error) {
    for (const path of written) await unlink(path).catch(() => {});
    await rmdir(src).catch(() => {});
    if (created) await rmdir(root).catch(() => {});
    throw error;
  }
}

async function createPackedStarter(path: string): Promise<void> {
  const directory = await mkdtemp(join(tmpdir(), "oxitone-new-"));
  try {
    await createStarter(directory, basename(path).slice(0, -4));
    await packProject(directory, path);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

export async function createProject(root: string, folderTitle?: string): Promise<void> {
  if (isOxi(root)) await createPackedStarter(root);
  else await createStarter(root, folderTitle);
}

export async function runInit(args: readonly string[]): Promise<void> {
  const help =
    "Usage: oxitone init [directory|song.oxi]\nCreate a TypeScript song in a new .oxi file or empty directory (default .).\nNo packages are downloaded. Try oxitone init my-song";
  if (args.length === 1 && (args[0] === "-h" || args[0] === "--help")) {
    console.log(help);
    return;
  }
  const directory = args[0] ?? ".";
  if (args.length > 1 || directory.startsWith("-") || !directory.trim()) {
    console.error(help);
    process.exitCode = 2;
    return;
  }
  const root = resolve(directory);
  try {
    await createProject(root);
    if (isOxi(root)) {
      const quoted = "'" + root.replaceAll("'", "'\\''") + "'";
      console.log(`Created ${root}\n  oxitone daw ${quoted}\n  oxitone unpack ${quoted}`);
      return;
    }
  } catch (error) {
    if (OxitoneError.isOxitoneError(error)) throw error;
    throw new OxitoneError(
      ErrorCode.AssetUnavailable,
      `Cannot create project at ${root}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  const cd = root === process.cwd() ? [] : ["  cd '" + root.replaceAll("'", "'\\''") + "'"];
  console.log(
    [
      `Created ${root}`,
      "Edit src/song.ts to change the melody.",
      "",
      ...cd,
      "  oxitone render src/song.ts song.wav",
      "  oxitone daw .",
      "",
      "Using npx or pnpm dlx? Install the local CLI and editor types first.",
      "  pnpm install",
      "  pnpm run render",
      "  pnpm run daw",
    ].join("\n"),
  );
}
