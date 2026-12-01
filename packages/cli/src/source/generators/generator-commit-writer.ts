import ts from "typescript";
import { lstat, mkdir, realpath } from "node:fs/promises";
import { join, relative, resolve } from "node:path";
import { Pattern, type NoteInput, type Project } from "@oxitone/core";
import { cacheSample } from "@oxitone/native";
import {
  beatToWire,
  ErrorCode,
  OxitoneError,
  type GeneratedAudioImport,
  type GeneratedSampleDescriptor,
  type GeneratorArtifact,
  type GeneratorFitMode,
  type SourceNote,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import {
  appendProjectEdit,
  expectProject,
  restoreProject,
  type ExpectedProject,
} from "../editing/project-edit-writer.js";
import { formatSourceExpression, reindentEmitted } from "../syntax/format.js";
import { authoringImport, type ImportPatch } from "../syntax/imports.js";
import { expressionAt, sourceHash, sourceProgram } from "../syntax/program.js";

export interface CommitArtifactOptions {
  track?: number;
  startBeat: number;
  durationBeats?: number;
  fitMode: GeneratorFitMode;
  muteSourceClip?: boolean;
}

async function ensureSampleDir(root: string): Promise<string> {
  let directory = await realpath(root);
  for (const part of ["assets", "samples"]) {
    directory = join(directory, part);
    await mkdir(directory).catch((error: NodeJS.ErrnoException) => {
      if (error.code !== "EEXIST") throw error;
    });
    if (!(await lstat(directory)).isDirectory()) {
      throw new OxitoneError(ErrorCode.AssetUnavailable, "Sample asset directories cannot contain symlinks");
    }
  }
  return directory;
}

async function freezeAudio(
  filePath: string,
  samplesDir: string,
  baseDir: string,
  check: () => void,
): Promise<GeneratedSampleDescriptor> {
  const stat = await lstat(filePath);
  if (!stat.isFile() || stat.size > 256 * 1024 * 1024) {
    throw new OxitoneError(ErrorCode.AssetUnavailable, "Generated audio must be a regular file up to 256 MiB");
  }
  check();
  const cached = cacheSample(filePath, samplesDir);
  return {
    assetUri: relative(baseDir, cached.path).replaceAll("\\", "/"),
    sha256: cached.sha256,
    format: "wav",
    sampleRate: cached.sampleRate,
    channels: cached.channels,
    frames: cached.frames,
    provenance: cached.provenance,
  };
}

function resolveAudioFit(
  project: Project,
  startBeat: number,
  requestedBeats: number,
  fitMode: GeneratorFitMode,
  samples: readonly { frames: string | number; sampleRate: number }[],
): { tempoSync: GeneratorFitMode; durationBeats?: number } {
  if (fitMode === "off") return { tempoSync: "off" };
  if (fitMode === "repitch") return { tempoSync: "repitch", durationBeats: requestedBeats };
  const parsed = samples.map((s) => ({ frames: Number(s.frames), sampleRate: s.sampleRate }));
  const validStretch = (beats: number): boolean => {
    if (beats <= 0) return false;
    const end = startBeat + beats;
    const bpms = [
      project.tempoAt(startBeat),
      project.tempoAt(end),
      ...project.tempoMap.filter((s) => s.startBeat >= startBeat && s.startBeat <= end).map((s) => s.bpm),
    ];
    const lo = Math.max(Math.min(...bpms), 1e-9);
    const hi = Math.max(Math.max(...bpms), 1e-9);
    return parsed.every((s) => {
      if (!Number.isFinite(s.frames) || s.frames <= 0) return false;
      const minRatio = (beats * 60 * s.sampleRate) / (s.frames * hi);
      const maxRatio = (beats * 60 * s.sampleRate) / (s.frames * lo);
      return minRatio >= 0.25 && maxRatio <= 4.0;
    });
  };
  if (validStretch(requestedBeats)) return { tempoSync: "stretch", durationBeats: requestedBeats };
  const lead = parsed[0];
  if (!lead || !Number.isFinite(lead.frames) || lead.frames <= 0) return { tempoSync: "off" };
  const bpm = project.tempoAt(startBeat);
  const bpb = Math.max(project.beatsPerBarAt(project.beatsToBarBeat(startBeat).bar), 1);
  const snapped = Math.max(bpb, Math.round(((lead.frames / lead.sampleRate) * bpm) / 60 / bpb) * bpb);
  return validStretch(snapped) ? { tempoSync: "stretch", durationBeats: snapped } : { tempoSync: "off" };
}

function collectIdentifiers(file: ts.SourceFile): Set<string> {
  const used = new Set<string>();
  const visit = (node: ts.Node) => {
    if (ts.isIdentifier(node)) used.add(node.text);
    ts.forEachChild(node, visit);
  };
  visit(file);
  return used;
}

function emitPatternExpression(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  artifact: Extract<GeneratorArtifact, { kind: "pattern" }>,
  options: CommitArtifactOptions,
): Map<string, string> {
  const rank = (label: string) => (label === "default export" ? 0 : label === "return" ? 1 : 2);
  const site = [...before.projectSites].sort((a, b) => rank(a.label) - rank(b.label) || b.anchor.end - a.anchor.end)[0];
  if (!site || rank(site.label) > 1) {
    throw new OxitoneError(
      ErrorCode.EditNotRepresentable,
      "Pattern import requires a Project return or default export",
    );
  }
  const text = files.get(site.fileName)!;
  if (sourceHash(text) !== site.anchor.sourceHash) {
    throw new OxitoneError(ErrorCode.SourceChanged, "Project source changed");
  }
  const { file, checker } = sourceProgram(site.fileName, text);
  const expression = expressionAt(file, site.anchor.start, site.anchor.end);
  const patternImport = authoringImport(file, checker, expression, "Pattern");
  const projectType = /\.[cm]?tsx?$/.test(site.fileName)
    ? authoringImport(file, checker, expression, "Project")
    : undefined;
  const patternCtor = ts.createPrinter().printNode(ts.EmitHint.Expression, patternImport.expression, file);
  const used = collectIdentifiers(file);
  let idx = 0;
  const names = (n: number) => [`genProject${n}`, `genPattern${n}`, `genTrack${n}`, `genChannel${n}`, `genClip${n}`];
  while (names(idx).some((name) => used.has(name))) idx++;
  const [projVar, patVar, trkVar, chVar, clipVar] = names(idx) as [string, string, string, string, string];
  const patternJson = JSON.stringify({
    name: artifact.label,
    lengthBeats: artifact.lengthBeats,
    notes: artifact.notes,
  });
  const trackExpr =
    options.track !== undefined
      ? `${projVar}.tracks[${options.track}]`
      : `${projVar}.addTrack(${JSON.stringify(artifact.label)})`;
  const targetDuration = options.durationBeats ?? artifact.durationBeats;
  const lines = [
    `const ${patVar} = new ${patternCtor}(${patternJson});`,
    `const ${trkVar} = ${trackExpr};`,
    `if (!${trkVar}) throw new Error("Generated pattern target track no longer exists");`,
    `if (${trkVar}.channelIds.length === 0) {`,
    `  const ${chVar} = ${projVar}.channels[0] ?? ${projVar}.addChannel();`,
    `  ${trkVar}.use(${chVar});`,
    `}`,
    `const ${clipVar} = ${trkVar}.pattern(${patVar}).at(${projVar}.beatsToBarBeat(${options.startBeat}));`,
    ...(options.fitMode !== "off" && targetDuration !== artifact.lengthBeats
      ? [`${clipVar}.durationBeats = ${targetDuration};`]
      : []),
    `return ${projVar};`,
  ];
  const annotation = projectType
    ? `: ${ts.createPrinter().printNode(ts.EmitHint.Expression, projectType.expression, file)}`
    : "";
  const emitted = `((${projVar}${annotation}) => {\n${lines.join("\n")}\n})(${site.anchor.expression})`;
  const indent =
    text.slice(text.lastIndexOf("\n", site.anchor.start - 1) + 1, site.anchor.start).match(/^[\t ]*/)?.[0] ?? "";
  const replacement = reindentEmitted(
    site.fileName,
    formatSourceExpression(site.fileName, text, emitted),
    text.includes("\r\n") ? "\r\n" : "\n",
    indent,
  );
  let result = text.slice(0, site.anchor.start) + replacement + text.slice(site.anchor.end);
  const patches: ImportPatch[] = [
    ...(patternImport.patch ? [patternImport.patch] : []),
    ...(projectType?.patch ? [projectType.patch] : []),
  ].sort((a, b) => b.at - a.at);
  for (const patch of patches) {
    result = result.slice(0, patch.at) + patch.text + result.slice(patch.at);
  }
  const output = new Map(files);
  output.set(site.fileName, result);
  return output;
}

function toNoteInput(note: SourceNote): NoteInput {
  return {
    pitch: note.pitch,
    start: note.start,
    duration: note.duration,
    velocity: note.velocity,
    ...(note.offVelocity === undefined ? {} : { offVelocity: note.offVelocity }),
    ...(note.chance === undefined ? {} : { chance: note.chance }),
    ...(note.voice === undefined ? {} : { voice: note.voice }),
    ...(note.tags === undefined ? {} : { tags: note.tags }),
  };
}

/** Freeze generated media into content-addressed assets and build one reversible source candidate. */
export async function prepareGeneratorCommit(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  root: string,
  artifact: GeneratorArtifact,
  options: CommitArtifactOptions,
  check: () => void,
): Promise<{ files: Map<string, string>; expected: ExpectedProject }> {
  const project = restoreProject(before);
  if (artifact.kind === "pattern") {
    const track = options.track !== undefined ? project.tracks[options.track] : project.addTrack(artifact.label);
    if (!track) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Generated pattern target track no longer exists");
    }
    if (track.tempo !== undefined) {
      throw new OxitoneError(
        ErrorCode.EditNotRepresentable,
        "Pattern placement requires a Track following project tempo",
      );
    }
    if (track.channelIds.length === 0) {
      const channel = project.channels[0] ?? project.addChannel();
      track.use(channel);
    }
    const pattern = new Pattern({
      name: artifact.label,
      lengthBeats: artifact.lengthBeats,
      notes: artifact.notes.map(toNoteInput),
    });
    const clip = track.pattern(pattern).at(project.beatsToBarBeat(options.startBeat));
    const targetDuration = options.durationBeats ?? artifact.durationBeats;
    if (options.fitMode !== "off" && targetDuration !== artifact.lengthBeats) {
      clip.durationBeats = targetDuration;
    }
    return {
      files: emitPatternExpression(before, files, artifact, options),
      expected: expectProject(project),
    };
  }

  const samplesDir = await ensureSampleDir(root);
  const baseDir = await realpath(resolve(before.frame.assetBaseDir ?? root));
  const requestedBeats = options.durationBeats ?? artifact.durationBeats;
  const items = artifact.kind === "audioTake" ? [{ name: artifact.label, path: artifact.path }] : artifact.stems;
  const frozen = [];
  for (const item of items) {
    frozen.push({ name: item.name, sample: await freezeAudio(item.path, samplesDir, baseDir, check) });
  }
  const fit = resolveAudioFit(
    project,
    options.startBeat,
    requestedBeats,
    options.fitMode,
    frozen.map((entry) => entry.sample),
  );
  if (fit.tempoSync !== "off" && fit.durationBeats !== undefined) {
    const lengthWire = beatToWire(fit.durationBeats);
    for (const entry of frozen) entry.sample.musicalLengthBeats = lengthWire;
  }
  const timing = {
    startBeat: options.startBeat,
    ...(fit.durationBeats === undefined ? {} : { durationBeats: fit.durationBeats }),
    tempoSync: fit.tempoSync,
  };
  const edit: GeneratedAudioImport =
    artifact.kind === "audioTake"
      ? {
          kind: "audioTake",
          ...timing,
          ...(options.track === undefined ? { name: artifact.label } : { track: options.track }),
          sample: frozen[0]!.sample,
        }
      : {
          kind: "audioStems",
          ...timing,
          ...(options.muteSourceClip !== false && artifact.sourceClip ? { muteSourceClip: artifact.sourceClip } : {}),
          stems: frozen,
        };
  check();
  project.importGenerated(edit);
  return {
    files: appendProjectEdit(before, files, "importGenerated", edit).files,
    expected: expectProject(project),
  };
}
