import { randomUUID } from "node:crypto";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { GeneratorRunOutput } from "@oxitone/mcp";
import {
  ErrorCode,
  generatorArtifactSchema,
  OxitoneError,
  type GeneratorArtifact,
  type GeneratorCommand,
  type GeneratorJobView,
} from "@oxitone/protocol";

export interface GeneratorJobEntry {
  view: GeneratorJobView;
  controller: AbortController;
}

export function generatorDiagnostic(error: unknown): { code: string; message: string } {
  return {
    code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.PluginHostCrashed,
    message: (error instanceof Error ? error.message : String(error)).slice(0, 1024),
  };
}

/** Bounded session storage for running generator jobs and staged output artifacts. */
export class GeneratorJobStore {
  readonly jobs = new Map<string, GeneratorJobEntry>();
  readonly artifacts = new Map<string, GeneratorArtifact>();
  private stagingRoot: string | undefined;

  async ensureStagingDir(jobId: string): Promise<string> {
    if (!this.stagingRoot) {
      this.stagingRoot = await mkdtemp(join(tmpdir(), "oxitone-gen-staging-"));
    }
    return join(this.stagingRoot, jobId);
  }

  jobsView(): GeneratorJobView[] {
    return [...this.jobs.values()].map((job) => structuredClone(job.view));
  }

  takesView(): GeneratorArtifact[] {
    return [...this.artifacts.values()].map((artifact) => structuredClone(artifact));
  }

  addJob(job: GeneratorJobEntry): void {
    if (this.jobs.size >= 64) {
      for (const [id, entry] of this.jobs) {
        if (entry.view.status !== "running") {
          this.jobs.delete(id);
          if (this.jobs.size < 64) break;
        }
      }
    }
    this.jobs.set(job.view.id, job);
  }

  storeArtifacts(
    job: GeneratorJobEntry,
    command: Extract<GeneratorCommand, { kind: "run" }>,
    output: GeneratorRunOutput,
  ): void {
    const parseArtifact = (candidate: unknown): GeneratorArtifact => {
      const parsed = generatorArtifactSchema.safeParse(candidate);
      if (!parsed.success) {
        throw new OxitoneError(
          ErrorCode.DraftInvalid,
          `Invalid generator output: ${parsed.error.issues[0]?.message ?? "malformed artifact"}`,
        );
      }
      return parsed.data;
    };
    const push = (artifact: GeneratorArtifact) => {
      while (this.artifacts.size >= 256) {
        const oldest = this.artifacts.keys().next().value;
        if (oldest === undefined) break;
        this.artifacts.delete(oldest);
      }
      this.artifacts.set(artifact.id, artifact);
    };
    if (!output || typeof output !== "object" || !("kind" in output)) {
      throw new OxitoneError(ErrorCode.DraftInvalid, "Generator returned malformed output");
    }
    if (output.kind === "audioTakes") {
      if (!Array.isArray(output.takes) || output.takes.length === 0) {
        throw new OxitoneError(ErrorCode.AssetUnavailable, "Generator returned no audio takes");
      }
      const validated = output.takes.map((take, index) =>
        parseArtifact({
          kind: "audioTake",
          id: `art_${randomUUID()}`,
          jobId: job.view.id,
          generatorName: job.view.generatorName,
          label: (take.label?.trim() || `Take ${index + 1}`).slice(0, 256),
          path: take.path,
          startBeat: command.startBeat,
          durationBeats: take.durationBeats ?? command.durationBeats,
          ...(command.track === undefined ? {} : { track: command.track }),
        }),
      );
      validated.forEach(push);
    } else if (output.kind === "audioStems") {
      if (!Array.isArray(output.stems) || output.stems.length === 0) {
        throw new OxitoneError(ErrorCode.AssetUnavailable, "Generator returned no audio stems");
      }
      push(
        parseArtifact({
          kind: "audioStems",
          id: `art_${randomUUID()}`,
          jobId: job.view.id,
          generatorName: job.view.generatorName,
          label: (output.label?.trim() || "Stems").slice(0, 256),
          stems: output.stems.map((stem, index) => ({
            name: (stem.name?.trim() || `Stem ${index + 1}`).slice(0, 256),
            path: stem.path,
          })),
          startBeat: command.startBeat,
          durationBeats: output.durationBeats ?? command.durationBeats,
          ...(command.sourceClip ? { sourceClip: command.sourceClip } : {}),
        }),
      );
    } else if (output.kind === "pattern") {
      push(
        parseArtifact({
          kind: "pattern",
          id: `art_${randomUUID()}`,
          jobId: job.view.id,
          generatorName: job.view.generatorName,
          label: (output.label?.trim() || command.actionId).slice(0, 256),
          lengthBeats: output.lengthBeats,
          notes: output.notes,
          startBeat: command.startBeat,
          durationBeats: command.durationBeats,
          ...(command.track === undefined ? {} : { track: command.track }),
        }),
      );
    } else {
      throw new OxitoneError(ErrorCode.DraftInvalid, "Generator returned unsupported output kind");
    }
  }

  cancel(jobId: string): boolean {
    const job = this.jobs.get(jobId);
    if (!job || job.view.status !== "running") return false;
    job.controller.abort();
    job.view.status = "failed";
    job.view.error = { code: ErrorCode.PluginHostTimeout, message: "Cancelled" };
    return true;
  }

  close(): void {
    for (const job of this.jobs.values()) {
      if (job.view.status === "running") job.controller.abort();
    }
    if (this.stagingRoot) {
      const dir = this.stagingRoot;
      this.stagingRoot = undefined;
      void rm(dir, { recursive: true, force: true }).catch(() => {});
    }
  }
}
