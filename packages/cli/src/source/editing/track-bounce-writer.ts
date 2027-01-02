import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { renderAudio } from "@oxitone/native";
import { ErrorCode, OxitoneError, type TrackBounce } from "@oxitone/protocol";
import { withProjectEngine } from "../document/project-validate.js";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { appendProjectEdit, expectProject, restoreProject } from "./project-edit-writer.js";
import { freezeSampleAsset } from "./sample-asset.js";

/** Stands in for the recording while checking that the track can be replaced at all. */
const PLACEHOLDER: TrackBounce["sample"] = {
  assetUri: "assets/samples/bounce.wav",
  sha256: "0".repeat(64),
  format: "wav",
  sampleRate: 48_000,
  channels: 2,
  frames: "1",
};

/** The engine reports digital silence at this level. */
const SILENCE_DBFS = -144;

/** Render the accepted revision offline, freeze the file, then stage one reversible source edit. */
export async function prepareTrackBounce(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  root: string,
  track: number,
  check: () => void,
) {
  const trial = restoreProject(before);
  const id = trial.tracks[track]?.id;
  trial.bounceTrack({ track, sample: PLACEHOLDER }); // Refuse before spending time on a render.

  const staging = await mkdtemp(join(tmpdir(), "oxitone-bounce-"));
  try {
    const { files: rendered } = withProjectEngine(before.frame, (engine) =>
      renderAudio(engine, before.frame.snapshot, {
        path: join(staging, "track.wav"),
        assetBaseDir: resolve(before.frame.assetBaseDir ?? root),
        bitDepth: "float32",
        track: { id: id!, tap: "mixer-input" },
      }),
    );
    const file = rendered[0]!;
    if (file.peakDbfs <= SILENCE_DBFS)
      throw new OxitoneError(ErrorCode.EditNotRepresentable, "This track is silent, so there is nothing to bounce");
    const sample = await freezeSampleAsset(before, root, file.path, check);
    check();
    const edit: TrackBounce = { track, sample };
    const project = restoreProject(before);
    project.bounceTrack(edit);
    return { files: appendProjectEdit(before, files, "bounceTrack", edit).files, expected: expectProject(project) };
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}
