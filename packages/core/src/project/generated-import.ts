import { ErrorCode, OxitoneError, generatedAudioImportSchema, type GeneratedAudioImport } from "@oxitone/protocol";
import { Sample } from "../arrangement/sample.js";
import { parseAuthoring } from "../authoring-validation.js";
import { editPreflight } from "./edit-preflight.js";
import type { Project } from "./project.js";

function requireTarget<T>(value: T | undefined, message: string): T {
  if (value === undefined) throw new OxitoneError(ErrorCode.EditTargetMissing, message);
  return value;
}

/** Deterministically import single or multi-stem generated audio with preflight atomicity. */
export function importGenerated(project: Project, input: GeneratedAudioImport): void {
  const edit = parseAuthoring(generatedAudioImportSchema, input, "project.importGenerated");
  applyGenerated(editPreflight(project), edit);
  applyGenerated(project, edit);
}

function applyGenerated(project: Project, edit: GeneratedAudioImport): void {
  project.assertMutable();
  if (project.revisionBigInt > 0xffff_ffff_ffff_ffffn - 128n) {
    throw new OxitoneError(ErrorCode.InvalidProject, "project revision exhausted");
  }
  if (edit.kind === "audioTake") {
    Sample.fromSpec({ ...edit.sample, id: "smp_preflight" });
    const track =
      edit.track !== undefined
        ? requireTarget(project.tracks[edit.track], "Generated audio target track no longer exists")
        : project.addTrack(edit.name ?? "Generated Audio");
    if (track.tempo !== undefined) {
      throw new OxitoneError(
        ErrorCode.EditNotRepresentable,
        "Generated audio placement requires a Track following project tempo",
      );
    }
    const sample = project.importSampleRef({ ...edit.sample, id: "smp_import" });
    project.createSampleClip(track, sample, project.beatsToBarBeat(edit.startBeat), {
      tempoSync: edit.tempoSync,
      ...(edit.durationBeats === undefined ? {} : { durationBeats: edit.durationBeats }),
    });
    return;
  }
  for (const [index, stem] of edit.stems.entries()) {
    Sample.fromSpec({ ...stem.sample, id: `smp_preflight_${index}` });
  }
  if (edit.muteSourceClip) {
    const sourceSample = requireTarget(
      project.samples[edit.muteSourceClip.sample],
      "Source sample reference no longer exists",
    );
    const sourceClip = requireTarget(
      project.sampleClips[edit.muteSourceClip.clip],
      "Source sample clip no longer exists",
    );
    if (sourceClip.toSpec().sampleId !== sourceSample.id) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Source sample clip resource changed");
    }
    sourceClip.enabled = false;
  }
  const position = project.beatsToBarBeat(edit.startBeat);
  for (const stem of edit.stems) {
    const sample = project.importSampleRef({ ...stem.sample, id: "smp_import" });
    const track = project.addTrack(stem.name);
    project.createSampleClip(track, sample, position, {
      tempoSync: edit.tempoSync,
      ...(edit.durationBeats === undefined ? {} : { durationBeats: edit.durationBeats }),
      ...(stem.gain === undefined ? {} : { gain: stem.gain }),
      ...(stem.pan === undefined ? {} : { pan: stem.pan }),
    });
  }
}
