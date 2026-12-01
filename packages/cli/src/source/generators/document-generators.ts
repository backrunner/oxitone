import { randomUUID } from "node:crypto";
import { inspectMcpServer } from "@oxitone/mcp";
import {
  ErrorCode,
  OxitoneError,
  type DocumentView,
  type GeneratorAction,
  type GeneratorArtifact,
  type GeneratorCatalogEntry,
  type GeneratorCommand,
  type GeneratorJobView,
} from "@oxitone/protocol";
import { assertArrangement } from "../editing/arrangement-writer.js";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import { checkSourceReads, type SourceRead } from "../files/read-set.js";
import { prepareGeneratorCommit } from "./generator-commit-writer.js";
import {
  addUserMcpServer,
  discoverGenerators,
  removeUserMcpServer,
  type DiscoveredGenerator,
} from "./generator-discovery.js";
import { generatorDiagnostic, GeneratorJobStore, type GeneratorJobEntry } from "./generator-job-store.js";
import {
  buildMusicalContext,
  renderReferenceAudio,
  resolveSourceClipAudio,
  runGeneratorPlugin,
} from "./generator-runner.js";

interface GeneratorOwner {
  ready(revision: number): ProjectEvaluation;
  files(): ReadonlyMap<string, string>;
  emit(): void;
  transact(
    before: ProjectEvaluation,
    files: Map<string, string>,
    validate: (candidate: ProjectEvaluation) => void,
  ): Promise<DocumentView>;
}

interface InspectedState {
  actions: GeneratorAction[];
  status: GeneratorCatalogEntry["status"];
  diagnostic?: string;
}

/** Coordinates generator catalog discovery, async MCP/module jobs, and artifact commits. */
export class DocumentGenerators {
  private entries: DiscoveredGenerator[] = [];
  private reads: SourceRead[] = [];
  private readonly inspected = new Map<string, InspectedState>();
  private readonly store = new GeneratorJobStore();
  private closed = false;

  constructor(
    private readonly root: string,
    private readonly owner: GeneratorOwner,
  ) {}

  get dependencyPaths(): string[] {
    return this.reads.flatMap((read) => [read.path, read.realPath]);
  }

  async checkReads(): Promise<void> {
    await checkSourceReads(this.reads);
  }

  catalogView(): GeneratorCatalogEntry[] {
    return this.entries.map((item) => {
      const override = this.inspected.get(item.entry.handle);
      if (!override) return structuredClone(item.entry);
      return structuredClone({
        ...item.entry,
        status: override.status,
        actions: override.actions.length > 0 ? override.actions : item.entry.actions,
        ...(override.diagnostic ? { diagnostic: override.diagnostic } : {}),
      });
    });
  }

  jobsView(): GeneratorJobView[] {
    return this.store.jobsView();
  }

  takesView(): GeneratorArtifact[] {
    return this.store.takesView();
  }

  async refresh(check: () => void = () => {}): Promise<void> {
    const discovered = await discoverGenerators(this.root);
    check();
    this.entries = discovered.generators;
    this.reads = discovered.reads;
    const handles = new Set(this.entries.map((item) => item.entry.handle));
    for (const handle of this.inspected.keys()) {
      if (!handles.has(handle)) this.inspected.delete(handle);
    }
  }

  async command(revision: number, command: GeneratorCommand, check: () => void): Promise<void> {
    switch (command.kind) {
      case "refresh":
        await this.refresh(check);
        this.owner.emit();
        return;
      case "addMcp":
        await addUserMcpServer(command.server);
        await this.refresh(check);
        this.owner.emit();
        return;
      case "removeMcp":
        if (!(await removeUserMcpServer(command.generator))) {
          throw new OxitoneError(ErrorCode.EditTargetMissing, "User MCP server registration was not found");
        }
        await this.refresh(check);
        this.owner.emit();
        return;
      case "inspect":
        await this.inspect(command.generator);
        return;
      case "run":
        await this.startRun(revision, command);
        return;
      case "cancel":
        this.cancelJob(command.jobId);
        return;
      case "discard":
        this.store.artifacts.delete(command.artifactId);
        this.owner.emit();
        return;
      case "commit":
        await this.commitArtifact(revision, command, check);
        return;
    }
  }

  private findGenerator(handle: string): DiscoveredGenerator {
    const item = this.entries.find((entry) => entry.entry.handle === handle);
    if (!item || !item.manifest) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "Selected generator is unavailable");
    }
    return item;
  }

  private async inspect(handle: string): Promise<void> {
    const item = this.findGenerator(handle);
    if (item.manifest!.kind !== "mcp") {
      this.inspected.set(handle, { actions: item.entry.actions, status: item.entry.status });
      this.owner.emit();
      return;
    }
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 15_000);
    try {
      const actions = await inspectMcpServer(item.manifest!.transport, controller.signal);
      this.inspected.set(handle, { actions: actions.length > 0 ? actions : item.entry.actions, status: "ready" });
    } catch (error) {
      this.inspected.set(handle, {
        actions: item.entry.actions,
        status: "invalid",
        diagnostic: generatorDiagnostic(error).message,
      });
      throw error;
    } finally {
      clearTimeout(timer);
      this.owner.emit();
    }
  }

  private async startRun(revision: number, command: Extract<GeneratorCommand, { kind: "run" }>): Promise<void> {
    const before = this.owner.ready(revision);
    const generator = this.findGenerator(command.generator);
    const actions = this.inspected.get(generator.entry.handle)?.actions ?? generator.entry.actions;
    const action = actions.find((candidate) => candidate.id === command.actionId);
    if (!action) throw new OxitoneError(ErrorCode.EditTargetMissing, `Unknown generator action: ${command.actionId}`);
    for (const field of action.fields) {
      if (field.required) {
        const value = command.values[field.id];
        if (value === undefined || (typeof value === "string" && value.trim().length === 0)) {
          throw new OxitoneError(ErrorCode.InvalidProject, `${field.label} is required`);
        }
      }
    }
    const sourceAudioPath = command.sourceClip
      ? await resolveSourceClipAudio(before, this.root, command.sourceClip)
      : undefined;
    const jobId = `job_${randomUUID()}`;
    const stagingDir = await this.store.ensureStagingDir(jobId);
    const referenceAudioPath =
      command.referenceAudio && action.acceptsReferenceAudio
        ? await renderReferenceAudio(before, this.root, command.startBeat, command.durationBeats, stagingDir)
        : undefined;
    const musicalContext = buildMusicalContext(before, command.startBeat, command.durationBeats);
    const job: GeneratorJobEntry = {
      controller: new AbortController(),
      view: {
        id: jobId,
        generator: generator.entry.handle,
        generatorName: generator.entry.displayName,
        actionId: action.id,
        actionKind: action.kind,
        status: "running",
        progress: "Starting...",
        ...(command.track === undefined ? {} : { track: command.track }),
        startBeat: command.startBeat,
        durationBeats: command.durationBeats,
      },
    };
    this.store.addJob(job);
    this.owner.emit();
    void this.executeBackground(job, generator, action, command, musicalContext, stagingDir, {
      ...(referenceAudioPath === undefined ? {} : { referenceAudioPath }),
      ...(sourceAudioPath === undefined ? {} : { sourceAudioPath }),
    });
  }

  private async executeBackground(
    job: GeneratorJobEntry,
    generator: DiscoveredGenerator,
    action: GeneratorAction,
    command: Extract<GeneratorCommand, { kind: "run" }>,
    musicalContext: ReturnType<typeof buildMusicalContext>,
    stagingDir: string,
    paths: { referenceAudioPath?: string; sourceAudioPath?: string },
  ): Promise<void> {
    try {
      const output = await runGeneratorPlugin(generator, action, command.values, musicalContext, {
        stagingDir,
        signal: job.controller.signal,
        ...(paths.referenceAudioPath === undefined ? {} : { referenceAudioPath: paths.referenceAudioPath }),
        ...(paths.sourceAudioPath === undefined ? {} : { sourceAudioPath: paths.sourceAudioPath }),
        reportProgress: (progress) => {
          if (this.closed || job.controller.signal.aborted) return;
          job.view.progress = progress.slice(0, 512);
          this.owner.emit();
        },
      });
      if (this.closed || job.controller.signal.aborted) return;
      this.store.storeArtifacts(job, command, output);
      job.view.status = "completed";
      job.view.progress = "Ready";
      this.owner.emit();
    } catch (error) {
      if (this.closed) return;
      job.view.status = "failed";
      job.view.error = generatorDiagnostic(error);
      this.owner.emit();
    }
  }

  cancelJob(jobId: string): void {
    if (this.store.cancel(jobId)) this.owner.emit();
  }

  private async commitArtifact(
    revision: number,
    command: Extract<GeneratorCommand, { kind: "commit" }>,
    check: () => void,
  ): Promise<void> {
    const artifact = this.store.artifacts.get(command.artifactId);
    if (!artifact) throw new OxitoneError(ErrorCode.EditTargetMissing, "Generated artifact is no longer available");
    const before = this.owner.ready(revision);
    const candidate = await prepareGeneratorCommit(
      before,
      this.owner.files(),
      this.root,
      artifact,
      {
        ...(command.track === undefined ? {} : { track: command.track }),
        startBeat: command.startBeat,
        ...(command.durationBeats === undefined ? {} : { durationBeats: command.durationBeats }),
        fitMode: command.fitMode,
        ...(command.muteSourceClip === undefined ? {} : { muteSourceClip: command.muteSourceClip }),
      },
      () => {
        check();
        this.owner.ready(revision);
      },
    );
    check();
    this.owner.ready(revision);
    await this.owner.transact(before, candidate.files, (evaluated) =>
      assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
    );
  }

  close(): void {
    this.closed = true;
    this.store.close();
  }
}
