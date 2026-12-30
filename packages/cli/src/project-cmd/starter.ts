import { existsSync } from "node:fs";
import { realpath } from "node:fs/promises";
import { dirname, join } from "node:path";
import { ErrorCode, OxitoneError, SOURCE_PROJECT_FORMAT_VERSION, type SourceProjectConfig } from "@oxitone/protocol";
import { cliPackageVersion, inspectSourceProjectCompatibility } from "../source/files/project-compatibility.js";

export interface Starter {
  template: "starter" | "empty";
  bpm: number;
}

export const defaults: Starter = { template: "starter", bpm: 120 };

const entry = "src/song.ts";
function song(title: string, { template, bpm }: Starter): string {
  const project = `const project = new Project({ name: ${JSON.stringify(title)}, seed: 42 });
project.setTempo(${bpm});`;
  if (template === "empty")
    return `import { Project } from "oxitone";

${project}

export default project;
`;
  return `import { Pattern, Project, wavetable } from "oxitone";

${project}

const keys = project.addChannel({
  name: "Keys",
  level: 0.5,
  pan: 0,
  mute: false,
  solo: false,
  instrument: wavetable({
    oscA: { wave: "triangle" },
    amp: { attack: 0.01, decay: 0.15, sustain: 0.5, release: 0.15 },
  }),
});

const melody = new Pattern({
  lengthBeats: 4,
  name: "Melody",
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
}

function json(value: unknown): string {
  return JSON.stringify(value, null, 2) + "\n";
}

function hasParentWorkspace(root: string): boolean {
  for (let parent = dirname(root); ; parent = dirname(parent)) {
    if (existsSync(join(parent, "pnpm-workspace.yaml"))) return true;
    if (dirname(parent) === parent) return false;
  }
}

export async function starterFiles(root: string, title: string, starter: Starter): Promise<Record<string, string>> {
  const versionRange = "^" + cliPackageVersion();
  const manifest: SourceProjectConfig = {
    formatVersion: SOURCE_PROJECT_FORMAT_VERSION,
    oxitone: versionRange,
    entry,
    sourceRoots: ["src"],
  };
  const compatibility = inspectSourceProjectCompatibility(root, manifest);
  if (!compatibility.compatible) {
    const packages = compatibility.localPackages.map((item) => item.name + "@" + item.version).join(", ");
    throw new OxitoneError(
      ErrorCode.ProtocolVersionUnsupported,
      `This workspace has ${packages}. New projects require Oxitone ${versionRange}. Choose another location or update the workspace SDK.`,
      { details: { path: root, localPackages: compatibility.localPackages, requiredOxitone: versionRange } },
    );
  }
  const name = title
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
        render: "oxitone render",
        midi: "oxitone export-midi src/song.ts song.mid",
      },
      dependencies: { oxitone: versionRange },
      devDependencies: { "@oxitone/cli": versionRange },
    }),
    "tsconfig.json": json({
      compilerOptions: { target: "ES2022", module: "NodeNext", strict: true, skipLibCheck: true, noEmit: true },
      include: ["src"],
    }),
    ".gitignore": "node_modules/\n/song.wav\n/song-*.wav\n/song.mid\n",
    [entry]: song(title, starter),
    "oxitone.json": json(manifest),
  };
  // pnpm 12 needs an explicit decision. The platform package provides esbuild's binary.
  if (!hasParentWorkspace(await realpath(root))) files["pnpm-workspace.yaml"] = "allowBuilds:\n  esbuild: false\n";
  return files;
}
