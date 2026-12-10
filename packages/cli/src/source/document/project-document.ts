import { randomUUID } from "node:crypto";
import { writeArrangement, assertArrangement } from "../editing/arrangement-writer.js";
import { writeProjectEdit } from "../editing/project-edit-writer.js";
import { writeParameterAutomation } from "../editing/parameter-automation-writer.js";
import { preparePluginAssignment, type PluginAssignment } from "../plugins/plugin-assignment.js";
import { prepareVst3AudioImport } from "../plugins/vst3-audio-import.js";
import { prepareSampleDrop } from "../editing/sample-drop-writer.js";
import { controlVst3Instance } from "../plugins/vst3-instance-control.js";
import type { Vst3Runtime } from "../../preview/vst3-client.js";
import { writeVst3Configuration } from "../editing/vst3-configuration-writer.js";
import { dirname, join, resolve } from "node:path";
import {
  canonicalEncode,
  ErrorCode,
  OxitoneError,
  type DocumentView,
  type NoteEdit,
  type PreviewSnapshotFrame,
  type MaterializationReview,
  type AutomationRangeEdit,
} from "@oxitone/protocol";
import { projectSourceFiles } from "../files/project-files.js";
import { resolveSourceProject, SOURCE_PROJECT_MANIFEST } from "../files/project-config.js";
import { evaluateSourceProject, type ProjectEvaluation } from "../eval/project-evaluation.js";
import { assertProjectNoteEdit, assertProjectAutomationEdit, assertFrameConfiguration } from "./project-equivalence.js";
import { validateProjectFrame } from "./project-validate.js";
import { writePatternEdit, type PatternWriteResult } from "../editing/pattern-writer.js";
import { noteEditExtent } from "../editing/pattern-extent.js";
import { materializePatternReference, writeLiteralPatternEdit } from "../editing/materialize.js";
import { checkSourceReads } from "../files/read-set.js";
import { sourceHash } from "../syntax/program.js";
import { SourceSaveStore } from "../save/source-save.js";
import { SourceOwnership } from "../files/ownership.js";
import {
  checkConflict,
  checkProjectText,
  projectModified,
  projectSaveFiles,
  readProjectDisk,
} from "../files/project-disk.js";
import { imageHash } from "../save/save-journal.js";
import { ProjectPluginCatalog } from "../plugins/project-plugins.js";
import { writeAutomationRange } from "../editing/automation-writer.js";
import { writeConfigurationEdit } from "../editing/configuration-writer.js";
import { assertProjectConfigurationEdit, assertProjectEquivalent } from "./project-equivalence.js";
import type { ConfigurationEdit } from "@oxitone/protocol";
import type { RackMaterializationReview } from "@oxitone/protocol";
import { materializeRack } from "../editing/rack-writer.js";
import { lintSourceCandidate, resetSourceLintCache } from "../syntax/eslint-fix.js";
import { resetSourceFormatCache } from "../syntax/format.js";
import { writeEffectOrder, projectOrderEdit } from "../editing/effect-order-writer.js";
import { projectSites } from "./project-sites.js";
import {
  resolveFallbackConfigurationTarget,
  writeFallbackAutomationCandidate,
  writeFallbackConfigurationCandidate,
} from "../editing/project-fallback-writers.js";
import { resolveFallbackPattern, writeFallbackPatternCandidate } from "../editing/project-pattern-fallback.js";
import { PluginLifecycle, type PluginTaskRunner } from "../plugins/plugin-lifecycle.js";
import { mergeThreeWay } from "../save/three-way-merge.js";
import { sourceSpan } from "../eval/source-timing.js";
import { DocumentGenerators } from "../generators/document-generators.js";
import { DocumentVst3Recording } from "./vst3-recording.js";

export interface ProjectDocumentOptions {
  entry: string;
  projectRoot?: string;
  sourceRoots?: readonly string[];
  readPaths?: readonly string[];
  pluginTaskRunner?: PluginTaskRunner;
  vst3Runtime?: Vst3Runtime;
}
function changed(): never {
  throw new OxitoneError(ErrorCode.SourceChanged, "document revision changed or conflicts with external source");
}
const textBytes = (files: ReadonlyMap<string, string>) =>
  [...files.values()].reduce((sum, text) => sum + Buffer.byteLength(text), 0);
const diagnostic = (error: unknown) => ({
  code: OxitoneError.isOxitoneError(error) ? error.code : ErrorCode.DraftInvalid,
  message: error instanceof Error ? error.message : String(error),
});

/** One document owns all local code buffers, accepted project data and the shared Undo/Save history. */
export class ProjectDocument {
  readonly sessionId = randomUUID();
  private files: Map<string, string>;
  private disk: Map<string, string>;
  private revision = 0;
  private acceptedRevision = -1;
  private savedRevision = 0;
  private status: DocumentView["status"] = "building";
  private saving = false;
  private conflicts: DocumentView["conflicts"] = [];
  private materialization:
    { review: MaterializationReview; files: Map<string, string>; evaluated: ProjectEvaluation } | undefined;
  private rackMaterialization:
    { review: RackMaterializationReview; files: Map<string, string>; evaluated: ProjectEvaluation } | undefined;
  private error?: DocumentView["diagnostic"];
  private accepted?: ProjectEvaluation;
  private generation = 0;
  private controller = new AbortController();
  private readonly listeners = new Set<(view: DocumentView) => void>();
  private readonly history: Map<string, string>[] = [];
  private readonly future: Map<string, string>[] = [];
  private readonly plugins: ProjectPluginCatalog;
  private readonly pluginLifecycle: PluginLifecycle;
  private readonly recordings: DocumentVst3Recording;
  private readonly generators: DocumentGenerators;
  private constructor(
    private readonly options: ProjectDocumentOptions,
    private readonly ownership: SourceOwnership,
    private readonly store: SourceSaveStore,
    files: Map<string, string>,
  ) {
    this.files = files;
    this.disk = new Map(files);
    const root = options.projectRoot ?? dirname(options.entry);
    this.plugins = new ProjectPluginCatalog(root);
    this.pluginLifecycle = new PluginLifecycle(root, options.pluginTaskRunner);
    this.generators = new DocumentGenerators(root, {
      ready: (revision) => this.ready(revision),
      files: () => this.files,
      emit: () => this.emit(),
      transact: (before, candidateFiles, validate) => this.transact(before, candidateFiles, validate),
    });
    this.recordings = new DocumentVst3Recording({
      runtime: options.vst3Runtime,
      ready: (revision) => this.ready(revision),
      isCurrent: (revision, before) =>
        this.status !== "closed" && this.revision === revision && this.accepted === before,
      handle: (site) => this.handle(site),
      files: () => this.files,
      emit: () => this.emit(),
      transact: (before, files, validate) =>
        this.transact(before, files, validate, (candidate) => {
          validate(candidate);
          this.adopt(files, candidate);
        }),
    });
  }

  static async open(options: ProjectDocumentOptions): Promise<ProjectDocument> {
    const resolved = await resolveSourceProject(options.entry);
    const entry = resolved.entry;
    const root = resolve(options.projectRoot ?? resolved.projectRoot);
    const roots = options.sourceRoots
      ? options.sourceRoots.map((item) => resolve(item))
      : options.projectRoot
        ? [root]
        : [...resolved.sourceRoots];
    const exclude = options.projectRoot || options.sourceRoots ? [] : [...resolved.exclude];
    const manifestPath =
      resolved.manifestPath && dirname(resolved.manifestPath) === root ? resolved.manifestPath : undefined;
    const ownershipOptions = { saveRoot: root, exclude, ...(manifestPath ? { manifestPath } : {}) };
    // Recover before discovery: a prepared journal can remove or restore whole source files.
    await SourceSaveStore.open(root, await SourceOwnership.open(roots, [], ownershipOptions));
    const { ownership, files } = await projectSourceFiles(roots, ownershipOptions);
    await ownership.assertWritable(entry);
    const store = await SourceSaveStore.open(root, ownership);
    const readPaths = [
      ...(options.readPaths ?? []),
      ...(resolved.manifestPath && !files.has(resolved.manifestPath) ? [resolved.manifestPath] : []),
    ];
    const document = new ProjectDocument(
      { ...options, entry, projectRoot: root, sourceRoots: roots, readPaths },
      ownership,
      store,
      files,
    );
    await document.rebuild();
    if (document.status !== "ready") await document.refreshPlugins(document.revision);
    return document;
  }
  get view(): DocumentView {
    return structuredClone({
      sessionId: this.sessionId,
      projectRoot: this.options.projectRoot!,
      entry: this.options.entry,
      revision: this.revision,
      acceptedRevision: this.acceptedRevision,
      savedRevision: this.savedRevision,
      status: this.status,
      saving: this.saving,
      modified: projectModified(this.files, this.disk),
      ...projectSites(this.accepted, (site) => this.handle(site)),
      files: [...this.files].map(([path, text]) => ({ path, text })),
      conflicts: this.conflicts,
      plugins: this.plugins.view(this.accepted?.frame),
      generators: this.generators.catalogView(),
      generatorJobs: this.generators.jobsView(),
      generatorTakes: this.generators.takesView(),
      vst3Bundles: this.plugins.vst3Bundles,
      ...(this.recordings.view ? { vst3Recording: this.recordings.view } : {}),
      ...(this.rackMaterialization ? { rackMaterialization: this.rackMaterialization.review } : {}),
      ...(this.materialization ? { materialization: this.materialization.review } : {}),
      ...(this.error ? { diagnostic: this.error } : {}),
    });
  }
  get frame(): PreviewSnapshotFrame | undefined {
    if (!this.accepted) return;
    const frame = structuredClone(this.accepted.frame);
    frame.snapshot.revision = String(this.acceptedRevision + 1);
    frame.hash = sourceHash(canonicalEncode(JSON.parse(JSON.stringify(frame))));
    return frame;
  }
  get dependencyPaths(): readonly string[] {
    return [
      ...new Set([
        ...this.files.keys(),
        ...this.disk.keys(),
        ...this.plugins.dependencyPaths,
        ...this.generators.dependencyPaths,
        ...(this.accepted?.reads ?? []).flatMap((read) => [read.path, read.realPath]),
      ]),
    ];
  }
  subscribe(listener: (view: DocumentView) => void): () => void {
    this.listeners.add(listener);
    this.notify(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
  private notify(listener: (view: DocumentView) => void): void {
    try {
      listener(this.view);
    } catch {
      this.listeners.delete(listener);
    }
  }
  private emit(): void {
    for (const listener of this.listeners) this.notify(listener);
  }
  private handle(site: { handle: string }): string {
    return `${this.sessionId}:${this.acceptedRevision}:${site.handle}`;
  }
  private stripHandle(value: string): string | undefined {
    const prefix = `${this.sessionId}:${this.acceptedRevision}:`;
    return value.startsWith(prefix) ? value.slice(prefix.length) : undefined;
  }
  private current(revision: number): void {
    if (this.status === "closed" || this.saving || this.revision !== revision) changed();
  }
  private ready(revision: number): ProjectEvaluation {
    this.current(revision);
    if (this.status !== "ready" || !this.accepted || this.acceptedRevision !== revision)
      throw new OxitoneError(ErrorCode.DraftInvalid, "editing requires a valid, conflict-free project");
    return this.accepted;
  }
  private begin(): number {
    this.recordings.invalidate();
    return this.beginControl();
  }
  private beginControl(): number {
    this.materialization = undefined;
    this.rackMaterialization = undefined;
    this.controller.abort();
    this.controller = new AbortController();
    return ++this.generation;
  }
  private check(generation: number): void {
    if (this.status === "closed" || generation !== this.generation) changed();
  }
  private record(stack: Map<string, string>[], files: Map<string, string>): void {
    stack.push(new Map(files));
    while (stack.length > 128 || stack.reduce((sum, files) => sum + textBytes(files), 0) > 32 * 1024 * 1024)
      stack.shift();
  }
  private async evaluate(files: ReadonlyMap<string, string>, generation: number): Promise<ProjectEvaluation> {
    checkProjectText(files);
    const removed = [...this.disk.keys()].filter((path) => !files.has(path));
    const result = await evaluateSourceProject(
      this.options.entry,
      files,
      this.ownership,
      this.controller.signal,
      this.options.readPaths,
      removed,
      this.options.projectRoot,
    );
    this.check(generation);
    validateProjectFrame(result.frame);
    await checkSourceReads(result.reads);
    this.check(generation);
    return result;
  }
  private async rebuild(): Promise<DocumentView> {
    if (this.conflicts.length) {
      this.begin();
      this.status = "conflict";
      this.emit();
      return this.view;
    }
    // Workspace style configs may have changed alongside the source.
    resetSourceFormatCache();
    resetSourceLintCache();
    const generation = this.begin();
    this.status = "building";
    this.error = undefined;
    this.emit();
    try {
      this.accepted = await this.evaluate(this.files, generation);
      this.acceptedRevision = this.revision;
      this.status = "ready";
      await this.refreshPlugins(this.revision);
    } catch (error) {
      this.check(generation);
      this.status = "invalid";
      this.error = diagnostic(error);
    }
    this.emit();
    return this.view;
  }
  async changeCode(revision: number, fileName: string, text: string): Promise<DocumentView> {
    this.current(revision);
    fileName = resolve(fileName);
    if (!this.files.has(fileName))
      throw new OxitoneError(ErrorCode.EditNotRepresentable, "file is not part of the source document");
    if (this.files.get(fileName) === text) return this.view;
    const files = new Map(this.files);
    files.set(fileName, text);
    checkProjectText(files);
    this.record(this.history, this.files);
    this.future.length = 0;
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async createFile(revision: number, fileName: string, text: string): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    fileName = resolve(this.options.projectRoot!, fileName);
    if (this.files.has(fileName))
      throw new OxitoneError(ErrorCode.EditTargetMissing, "source file already exists in the document");
    const files = new Map(this.files);
    files.set(fileName, text);
    checkProjectText(files);
    if (this.disk.has(fileName)) {
      await this.ownership.assertWritable(fileName);
      this.check(generation);
      this.current(revision);
    } else
      await this.ownership.enroll(fileName, () => {
        this.check(generation);
        this.current(revision);
      });
    this.record(this.history, this.files);
    this.future.length = 0;
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async renameFile(revision: number, fileName: string, nextFileName: string): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    const sourcePath = resolve(this.options.projectRoot!, fileName);
    const targetPath = resolve(this.options.projectRoot!, nextFileName);
    if (sourcePath === targetPath) return this.view;
    if (sourcePath === this.options.entry) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "cannot rename the project entry file");
    }
    if (sourcePath === join(this.options.projectRoot!, SOURCE_PROJECT_MANIFEST)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "cannot rename the project manifest file");
    }
    const text = this.files.get(sourcePath);
    if (text === undefined) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "source file is not part of the document");
    }
    if (this.files.has(targetPath)) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "destination source file already exists in the document");
    }
    if (this.disk.has(targetPath)) {
      await this.ownership.assertWritable(targetPath);
      this.check(generation);
      this.current(revision);
    } else {
      await this.ownership.enroll(targetPath, () => {
        this.check(generation);
        this.current(revision);
      });
    }
    const files = new Map(this.files);
    files.delete(sourcePath);
    files.set(targetPath, text);
    checkProjectText(files);
    this.record(this.history, this.files);
    this.future.length = 0;
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async deleteFile(revision: number, fileName: string): Promise<DocumentView> {
    this.current(revision);
    const sourcePath = resolve(this.options.projectRoot!, fileName);
    if (sourcePath === this.options.entry) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "cannot delete the project entry file");
    }
    if (sourcePath === join(this.options.projectRoot!, SOURCE_PROJECT_MANIFEST)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "cannot delete the project manifest file");
    }
    if (!this.files.has(sourcePath)) {
      throw new OxitoneError(ErrorCode.EditTargetMissing, "source file is not part of the document");
    }
    const files = new Map(this.files);
    files.delete(sourcePath);
    this.record(this.history, this.files);
    this.future.length = 0;
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async createDirectory(revision: number, directoryPath: string): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    const resolvedPath = resolve(this.options.projectRoot!, directoryPath);
    await this.ownership.createDirectory(resolvedPath);
    this.check(generation);
    this.current(revision);
    this.emit();
    return this.view;
  }
  async edit(
    revision: number,
    handle: string,
    operations: readonly NoteEdit[],
    placement?: string,
  ): Promise<DocumentView> {
    return this.noteCandidate(revision, handle, operations, "edit", placement);
  }
  async planMaterialize(
    revision: number,
    handle: string,
    operations: readonly NoteEdit[] = [],
    placement?: string,
  ): Promise<DocumentView> {
    return this.noteCandidate(revision, handle, operations, "materialize", placement);
  }
  private async noteCandidate(
    revision: number,
    handle: string,
    operations: readonly NoteEdit[],
    mode: "edit" | "materialize",
    placement?: string,
  ): Promise<DocumentView> {
    const before = this.ready(revision);
    const site = before.sites.find((site) => this.handle(site) === handle && site.invocations === 1);
    const fallback = !site
      ? (() => {
          const raw = this.stripHandle(handle);
          return raw ? resolveFallbackPattern(before, raw, placement) : undefined;
        })()
      : undefined;
    if (!site && !fallback) throw new OxitoneError(ErrorCode.EditTargetMissing, "source definition no longer exists");
    if (
      site &&
      placement &&
      (site.scope !== "reference" || site.placements.length !== 1 || site.placements[0] !== placement)
    ) {
      throw new OxitoneError(
        ErrorCode.EditScopeConflict,
        "this source boundary does not isolate the selected placement",
      );
    }
    if (!operations.length && mode === "edit") return this.view;
    let files: Map<string, string>;
    let targetPatternId: string;
    let candidateSource: import("@oxitone/protocol").PatternSourceDocument;
    let reviewFileName: string;
    let reviewBeforeText: string;
    let materializeSummary: { beforeNotes: number; afterNotes: number; retainsOriginalEvaluation: boolean } | undefined;
    if (site) {
      const lengthBeats = noteEditExtent(site.source, operations);
      const request = {
        fileName: site.fileName,
        text: this.files.get(site.fileName)!,
        anchor: site.anchor,
        source: site.source,
        operations,
        ...(lengthBeats === undefined ? {} : { lengthBeats }),
      };
      const detached = mode === "materialize" ? materializePatternReference(request) : undefined;
      const candidate: PatternWriteResult = detached ?? writeLiteralPatternEdit(request) ?? writePatternEdit(request);
      files = new Map(this.files);
      files.set(site.fileName, candidate.text);
      targetPatternId = site.patternId;
      candidateSource = candidate.source;
      reviewFileName = site.fileName;
      reviewBeforeText = request.text;
      if (detached) materializeSummary = detached.summary;
    } else {
      const candidate = writeFallbackPatternCandidate(before, this.files, fallback!, operations, mode);
      files = candidate.files;
      targetPatternId = fallback!.patternId;
      candidateSource = candidate.source;
      reviewFileName = candidate.fileName;
      reviewBeforeText = this.files.get(candidate.fileName)!;
      if (candidate.summary) materializeSummary = candidate.summary;
    }
    const generation = this.begin();
    this.status = "building";
    this.emit();
    try {
      await checkSourceReads(before.reads);
      this.check(generation);
      await this.polish(files);
      this.check(generation);
      const evaluated = await this.evaluate(files, generation);
      assertProjectNoteEdit(
        before.frame.snapshot,
        evaluated.frame.snapshot,
        targetPatternId,
        candidateSource,
        placement ?? fallback?.clipId,
      );
      // Plugin registrations and UI/resource configuration are also outside the scope of a note edit.
      assertFrameConfiguration(before.frame, evaluated.frame);
      await checkSourceReads(before.reads);
      this.check(generation);
      if (materializeSummary) {
        const effectivePlacement = placement ?? fallback?.clipId;
        this.materialization = {
          files,
          evaluated,
          review: {
            planId: randomUUID(),
            baseRevision: revision,
            fileName: reviewFileName,
            beforeText: reviewBeforeText,
            afterText: files.get(reviewFileName)!,
            affectedClips: effectivePlacement
              ? [effectivePlacement]
              : before.frame.snapshot.patternClips
                  .filter(
                    (clip) =>
                      clip.patternId === targetPatternId ||
                      before.frame.snapshot.patterns
                        .find((p) => p.id === clip.patternId)
                        ?.parts?.some((part) => part.patternId === targetPatternId),
                  )
                  .map((clip) => clip.id),
            beforeNotes: materializeSummary.beforeNotes,
            afterNotes: materializeSummary.afterNotes,
            losesGeneratorLink: true,
            retainsDependencyImports: true,
            retainsOriginalEvaluation: materializeSummary.retainsOriginalEvaluation,
          },
        };
        this.status = "ready";
        this.error = undefined;
      } else this.adopt(files, evaluated);
    } catch (error) {
      this.check(generation);
      this.status = "ready";
      this.error = diagnostic(error);
      this.emit();
      throw error;
    }
    this.emit();
    return this.view;
  }
  private adopt(files: Map<string, string>, evaluated: ProjectEvaluation): void {
    this.record(this.history, this.files);
    this.future.length = 0;
    this.materialization = undefined;
    this.rackMaterialization = undefined;
    this.files = files;
    this.accepted = evaluated;
    this.acceptedRevision = ++this.revision;
    this.status = "ready";
    this.error = undefined;
  }
  /** Project eslint --fix conforms emitted bytes to workspace rules without touching other spans. */
  private async polish(files: Map<string, string>): Promise<void> {
    for (const [fileName, text] of files) {
      const before = this.files.get(fileName);
      if (before !== undefined && before !== text) {
        files.set(fileName, await lintSourceCandidate(this.options.projectRoot!, fileName, before, text));
      }
    }
  }
  private async transact(
    before: ProjectEvaluation,
    files: Map<string, string>,
    validate: (candidate: ProjectEvaluation) => void,
    accept: (candidate: ProjectEvaluation) => void = (candidate) => this.adopt(files, candidate),
    expectedFrame = before.frame,
  ): Promise<DocumentView> {
    const generation = this.begin();
    this.status = "building";
    this.emit();
    try {
      await checkSourceReads(before.reads);
      this.check(generation);
      await this.polish(files);
      this.check(generation);
      const evaluated = await this.evaluate(files, generation);
      validate(evaluated);
      assertFrameConfiguration(expectedFrame, evaluated.frame);
      await checkSourceReads(before.reads);
      this.check(generation);
      accept(evaluated);
      this.status = "ready";
      this.error = undefined;
    } catch (error) {
      this.check(generation);
      this.status = "ready";
      this.error = diagnostic(error);
      this.emit();
      throw error;
    }
    this.emit();
    return this.view;
  }
  async editAutomationRange(
    revision: number,
    handle: string,
    edit: AutomationRangeEdit,
    lane?: string,
    clipId?: string,
  ): Promise<DocumentView> {
    const before = this.ready(revision),
      site = before.automationSites.find((site) => this.handle(site) === handle);
    if (!site) {
      const raw = this.stripHandle(handle);
      const fallback = raw ? writeFallbackAutomationCandidate(before, this.files, raw, edit, lane, clipId) : undefined;
      if (!fallback) throw new OxitoneError(ErrorCode.EditTargetMissing, "automation source is no longer present");
      if ("projectEdit" in fallback) return this.configure(revision, fallback.projectEdit);
      return this.transact(before, fallback.files, (evaluated) =>
        assertProjectAutomationEdit(before.frame.snapshot, evaluated.frame.snapshot, fallback.lanes, fallback.source),
      );
    }
    if (lane && (site.scope !== "reference" || site.lanes.length !== 1 || site.lanes[0] !== lane)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this lane");
    }
    let sourceEdit = edit;
    if (clipId !== undefined) {
      const clip = before.frame.snapshot.automationClips?.find((item) => item.id === clipId);
      if (!clip || !site.lanes.includes(clip.laneId))
        throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip is not part of this source site");
      const start = Number(clip.startBeat.numerator) / Number(clip.startBeat.denominator);
      const duration =
        clip.durationBeats === undefined
          ? 0
          : Number(clip.durationBeats.numerator) / Number(clip.durationBeats.denominator);
      if (edit.start < start || edit.end > start + duration)
        throw new OxitoneError(ErrorCode.EditScopeConflict, "automation edit falls outside the selected clip");
      // Replacement points are already local to the edited range (the same
      // convention as source-local replaceRange); only the clip window moves.
      sourceEdit = { ...edit, start: edit.start - start, end: edit.end - start };
      const siblings = (before.frame.snapshot.automationClips ?? []).filter(
        (item) => item.laneId === clip.laneId && item.enabled !== false,
      );
      if (siblings.length > 1) {
        const laneIndex = before.arrangementOrder.automation.indexOf(clip.laneId);
        const clipIndex = before.arrangementOrder.automationClips.indexOf(clip.id);
        if (laneIndex < 0 || clipIndex < 0)
          throw new OxitoneError(ErrorCode.EditTargetMissing, "automation clip order missing");
        return this.configure(revision, {
          kind: "automationRange",
          index: laneIndex,
          clip: clipIndex,
          edit: sourceEdit,
        });
      }
    }
    const candidate = writeAutomationRange(site.fileName, this.files.get(site.fileName)!, site, sourceEdit);
    const files = new Map(this.files);
    files.set(site.fileName, candidate.text);
    return this.transact(before, files, (evaluated) =>
      assertProjectAutomationEdit(
        before.frame.snapshot,
        evaluated.frame.snapshot,
        lane ? [lane] : site.lanes,
        candidate.source,
      ),
    );
  }
  async arrange(revision: number, edit: import("@oxitone/protocol").ArrangementEdit): Promise<DocumentView> {
    const before = this.ready(revision),
      candidate = writeArrangement(before, this.files, edit);
    if (!candidate) return this.view;
    return this.transact(before, candidate.files, (evaluated) =>
      assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
    );
  }
  async sampleDrop(revision: number, drop: import("@oxitone/protocol").SampleDrop): Promise<DocumentView> {
    const before = this.ready(revision),
      generation = this.generation;
    const candidate = await prepareSampleDrop(before, this.files, this.options.projectRoot!, drop, () => {
      this.check(generation);
      this.ready(revision);
    });
    return this.transact(before, candidate.files, (evaluated) =>
      assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
    );
  }
  async configure(revision: number, edit: import("@oxitone/protocol").ProjectEdit): Promise<DocumentView> {
    const before = this.ready(revision),
      candidate = writeProjectEdit(before, this.files, edit);
    if (!candidate) return this.view;
    return this.transact(before, candidate.files, (evaluated) =>
      assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
    );
  }
  /** One transaction adds a Track, a parameter automation lane and its Playlist clip. */
  async automateParameter(
    revision: number,
    edit: import("@oxitone/protocol").ParameterAutomationEdit,
  ): Promise<DocumentView> {
    const before = this.ready(revision),
      candidate = writeParameterAutomation(before, this.files, edit);
    return this.transact(before, candidate.files, (evaluated) =>
      assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
    );
  }
  async assignPlugin(revision: number, input: PluginAssignment): Promise<DocumentView> {
    const before = this.ready(revision),
      generation = this.generation;
    await this.plugins.verify(input.plugin, before.frame, this.controller.signal, () => {
      this.check(generation);
      this.ready(revision);
    });
    const candidate = await preparePluginAssignment(before, this.files, this.plugins, input, this.options.projectRoot);
    this.check(generation);
    this.ready(revision);
    await this.transact(
      candidate.before,
      candidate.files,
      (evaluated) => assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
      undefined,
      candidate.expectedFrame,
    );
    return this.refreshPlugins(this.revision);
  }
  async confirmMaterialize(revision: number, planId: string): Promise<DocumentView> {
    const before = this.ready(revision),
      pending = this.materialization ?? this.rackMaterialization,
      generation = this.generation;
    if (!pending || pending.review.planId !== planId || pending.review.baseRevision !== revision) changed();
    await checkSourceReads(before.reads);
    await checkSourceReads(pending.evaluated.reads);
    this.check(generation);
    this.ready(revision);
    if (this.materialization !== pending && this.rackMaterialization !== pending) changed();
    this.begin();
    this.adopt(pending.files, pending.evaluated);
    this.emit();
    return this.view;
  }
  async editConfiguration(
    revision: number,
    handle: string,
    edit: ConfigurationEdit,
    usage?: string,
  ): Promise<DocumentView> {
    const before = this.ready(revision),
      site = before.configurationSites.find((site) => this.handle(site) === handle);
    if (!site) {
      const raw = this.stripHandle(handle);
      const fallback = raw ? writeFallbackConfigurationCandidate(before, this.files, raw, edit, usage) : undefined;
      if (!fallback) throw new OxitoneError(ErrorCode.EditTargetMissing, "plugin configuration is no longer present");
      if (fallback.unchanged) return this.view;
      return this.transact(before, fallback.files, (evaluated) =>
        assertProjectConfigurationEdit(
          before.frame.snapshot,
          evaluated.frame.snapshot,
          fallback.usages,
          fallback.config,
        ),
      );
    }
    if (usage && (site.scope !== "reference" || site.usages.length !== 1 || site.usages[0]!.handle !== usage)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this plugin use");
    }
    const candidate = writeConfigurationEdit(site.fileName, this.files.get(site.fileName)!, site, edit);
    if (canonicalEncode(candidate.config) === canonicalEncode(site.config)) return this.view;
    const files = new Map(this.files);
    files.set(site.fileName, candidate.text);
    return this.transact(before, files, (evaluated) =>
      assertProjectConfigurationEdit(before.frame.snapshot, evaluated.frame.snapshot, site.usages, candidate.config),
    );
  }
  async editEffectOrder(
    revision: number,
    handle: string,
    owner: string,
    order: readonly string[],
  ): Promise<DocumentView> {
    const done = sourceSpan("effect-order");
    try {
      const before = this.ready(revision),
        site = before.effectOwnerSites.find((site) => this.handle(site) === handle && site.owner === owner);
      if (!site) throw new OxitoneError(ErrorCode.EditTargetMissing, "isolated effect owner boundary no longer exists");
      const projectEdit = projectOrderEdit(before, owner, order, site, this.files);
      if (projectEdit) return await this.configure(revision, projectEdit);
      const text = this.files.get(site.fileName)!;
      const candidate = writeEffectOrder(text, site, before.frame.snapshot, order);
      if (candidate.text === text) return this.view;
      const files = new Map(this.files);
      files.set(site.fileName, candidate.text);
      return await this.transact(before, files, (evaluated) =>
        assertProjectEquivalent(candidate.expected, evaluated.frame.snapshot),
      );
    } finally {
      done();
    }
  }
  cancelMaterialize(revision: number, planId: string): DocumentView {
    this.current(revision);
    if (this.materialization?.review.planId === planId) {
      this.materialization = undefined;
      this.emit();
    }
    if (this.rackMaterialization?.review.planId === planId) {
      this.rackMaterialization = undefined;
      this.emit();
    }
    return this.view;
  }
  async planMaterializeRack(revision: number, handle: string, owner?: string): Promise<DocumentView> {
    const before = this.ready(revision),
      site = before.rackSites.find((site) => this.handle(site) === handle);
    if (!site) throw new OxitoneError(ErrorCode.EditTargetMissing, "effect chain is no longer present");
    if (owner && (site.scope !== "reference" || site.usages.length !== 1 || site.usages[0]!.owner !== owner)) {
      throw new OxitoneError(ErrorCode.EditScopeConflict, "source boundary does not isolate this chain");
    }
    const text = this.files.get(site.fileName)!,
      candidate = materializeRack(site.fileName, text, site);
    const files = new Map(this.files);
    files.set(site.fileName, candidate.text);
    return this.transact(
      before,
      files,
      (evaluated) => assertProjectEquivalent(before.frame.snapshot, evaluated.frame.snapshot),
      (evaluated) => {
        this.rackMaterialization = {
          files,
          evaluated,
          review: {
            planId: randomUUID(),
            baseRevision: revision,
            fileName: site.fileName,
            beforeText: text,
            afterText: files.get(site.fileName)!,
            affectedOwners: site.usages.map((usage) => usage.owner),
            effects: site.effects.length,
            retainsOriginalEvaluation: candidate.retainsOriginalEvaluation,
            retainsDependencyImports: true,
            losesGeneratorLink: true,
          },
        };
      },
    );
  }
  async undo(revision: number): Promise<DocumentView> {
    this.current(revision);
    const files = this.history.pop();
    if (!files) return this.view;
    this.record(this.future, this.files);
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async redo(revision: number): Promise<DocumentView> {
    this.current(revision);
    const files = this.future.pop();
    if (!files) return this.view;
    this.record(this.history, this.files);
    this.files = files;
    this.revision++;
    return this.rebuild();
  }
  async save(revision: number): Promise<DocumentView> {
    const accepted = this.ready(revision);
    const files = projectSaveFiles(this.files, this.disk);
    const generation = this.beginControl();
    if (!files.length) {
      this.emit();
      return this.view;
    }
    this.materialization = undefined;
    this.saving = true;
    this.emit();
    try {
      await this.store.save({ files, reads: accepted.reads, assertCurrent: () => this.check(generation) });
      this.disk = new Map(this.files);
      this.savedRevision = revision;
      for (const file of files) {
        if (file.text === null) {
          accepted.reads = accepted.reads.filter((read) => read.path !== file.path);
          this.ownership.markAbsent(file.path);
        } else {
          const owned = await this.ownership.assertWritable(file.path);
          accepted.reads = accepted.reads.map((read) =>
            read.realPath === owned.realPath ? { ...read, sha256: imageHash(file.text) } : read,
          );
        }
      }
    } finally {
      this.saving = false;
      this.emit();
    }
    return this.view;
  }
  async synchronizeDisk(): Promise<DocumentView> {
    this.current(this.revision);
    if (this.status === "building") return this.view;
    const generation = this.generation,
      revision = this.revision;
    const check = () => {
      this.check(generation);
      this.current(revision);
    };
    const external = await readProjectDisk(this.files, this.disk, check);
    check();
    if (external.conflicts.length) {
      if (JSON.stringify(this.conflicts) !== JSON.stringify(external.conflicts)) {
        this.begin();
        this.revision++;
      }
      this.conflicts = external.conflicts;
      this.status = "conflict";
      this.error = { code: ErrorCode.SourceChanged, message: "external source conflicts with the unsaved draft" };
      this.emit();
      return this.view;
    }
    if (!external.changed && this.status !== "invalid" && this.status !== "conflict") {
      try {
        if (this.accepted) await checkSourceReads(this.accepted.reads);
        check();
        try {
          await this.plugins.checkReads();
          await this.generators.checkReads();
          check();
        } catch {
          check();
          return this.refreshPlugins(revision);
        }
        return this.view;
      } catch {
        check();
      }
    }
    this.conflicts = [];
    this.files = external.files;
    this.disk = external.disk;
    this.history.length = 0;
    this.future.length = 0;
    this.revision++;
    if (!projectModified(this.files, this.disk)) this.savedRevision = this.revision;
    return this.rebuild();
  }
  async resolveDiskConflict(
    revision: number,
    fileName: string,
    diskHash: string,
    resolution: "use-disk" | "keep-draft" | "merge",
  ): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    const conflict = this.conflicts.find((item) => item.path === resolve(fileName));
    await checkConflict(conflict, diskHash);
    this.check(generation);
    this.current(revision);
    const draft = this.files.get(conflict!.path);
    const merged =
      resolution === "merge" && draft !== undefined
        ? mergeThreeWay(conflict!.baseline, draft, conflict!.disk)
        : undefined;
    if (resolution === "merge" && merged === undefined)
      throw new OxitoneError(
        ErrorCode.EditScopeConflict,
        "draft and disk edits overlap; choose one side or edit the conflict manually",
      );
    this.disk.set(conflict!.path, conflict!.disk);
    if (resolution === "use-disk") this.files.set(conflict!.path, conflict!.disk);
    else if (resolution === "merge") this.files.set(conflict!.path, merged!);
    this.conflicts = this.conflicts.filter((item) => item !== conflict);
    this.history.length = 0;
    this.future.length = 0;
    this.revision++;
    if (!projectModified(this.files, this.disk)) this.savedRevision = this.revision;
    return this.rebuild();
  }
  async refreshPlugins(revision: number): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    try {
      await this.plugins.refresh(
        this.accepted?.frame,
        () => {
          this.check(generation);
          this.current(revision);
        },
        this.files,
      );
      await this.generators.refresh(() => {
        this.check(generation);
        this.current(revision);
      });
    } catch (error) {
      this.check(generation);
      this.error = diagnostic(error);
    }
    this.emit();
    return this.view;
  }
  async verifyPlugin(revision: number, handle: string): Promise<DocumentView> {
    this.current(revision);
    const generation = this.generation;
    try {
      await this.plugins.verify(handle, this.accepted?.frame, this.controller.signal, () => {
        this.check(generation);
        this.current(revision);
      });
    } finally {
      this.emit();
    }
    return this.view;
  }
  async generatorCommand(revision: number, command: import("@oxitone/protocol").GeneratorCommand): Promise<void> {
    if (command.kind === "cancel") {
      this.generators.cancelJob(command.jobId);
      return;
    }
    this.current(revision);
    const generation = this.generation;
    await this.generators.command(revision, command, () => {
      this.check(generation);
      this.current(revision);
    });
  }
  async vst3Command(revision: number, command: import("@oxitone/protocol").Vst3WorkbenchCommand): Promise<void> {
    if (command.kind === "cancelRecording") return this.recordings.cancel(command.recordingId);
    this.current(revision);
    if (command.kind === "startRecording") return this.recordings.start(revision, command);
    if (command.kind === "stopRecording") return this.recordings.stop(revision, command.recordingId);
    const generation = this.generation;
    if (command.kind === "controlInstance" || command.kind === "captureInstance") {
      const before = this.ready(revision);
      const site = before.configurationSites.find((site) => this.handle(site) === command.site);
      if (!site) {
        const raw = this.stripHandle(command.site);
        const fallback = raw ? resolveFallbackConfigurationTarget(before, raw, command.usage) : undefined;
        if (!fallback)
          throw new OxitoneError(ErrorCode.EditScopeConflict, "VST3 source boundary no longer isolates this instance");
        const state = await controlVst3Instance(
          before,
          { config: fallback.config, usages: [fallback.usage] },
          String(revision + 1),
          { kind: command.kind === "captureInstance" ? "capture" : command.action },
          this.options.vst3Runtime,
          this.controller.signal,
          () => {
            this.check(generation);
            this.ready(revision);
          },
        );
        if (!state) return;
        await this.configure(revision, {
          kind: "pluginParameters",
          owner: fallback.ownerKind,
          index: fallback.ownerIndex,
          ...(fallback.slot === undefined ? {} : { slot: fallback.slot }),
          parameters: state.parameters,
          replaceParameters: true,
          state,
        });
        return;
      }
      if (
        site.usages.length !== 1 ||
        (command.usage && (site.scope !== "reference" || site.usages[0]?.handle !== command.usage))
      )
        throw new OxitoneError(ErrorCode.EditScopeConflict, "VST3 source boundary no longer isolates this instance");
      const state = await controlVst3Instance(
        before,
        site,
        String(revision + 1),
        { kind: command.kind === "captureInstance" ? "capture" : command.action },
        this.options.vst3Runtime,
        this.controller.signal,
        () => {
          this.check(generation);
          this.ready(revision);
        },
      );
      if (!state) return;
      const candidate = writeVst3Configuration(this.files.get(site.fileName)!, site, state);
      if (canonicalEncode(candidate.config) === canonicalEncode(site.config)) return;
      const files = new Map(this.files);
      files.set(site.fileName, candidate.text);
      await this.transact(before, files, (evaluated) =>
        assertProjectConfigurationEdit(before.frame.snapshot, evaluated.frame.snapshot, site.usages, candidate.config),
      );
      return;
    }
    if (command.kind === "attachRender") {
      const before = this.ready(revision);
      const candidate = await prepareVst3AudioImport(
        before,
        this.files,
        this.options.projectRoot!,
        this.plugins.view().find((entry) => entry.handle === command.plugin),
        command.name,
        command.startBeat,
        () => {
          this.check(generation);
          this.ready(revision);
        },
      );
      this.check(generation);
      this.ready(revision);
      await this.transact(before, candidate.files, (evaluated) =>
        assertArrangement(before.frame.snapshot, candidate.expected, evaluated),
      );
      return;
    }
    try {
      await this.plugins.vst3Command(command, this.accepted?.frame, this.controller.signal, () => {
        this.check(generation);
        this.current(revision);
      });
    } finally {
      this.emit();
    }
  }
  private async pluginTask(
    revision: number,
    task: import("../plugins/plugin-lifecycle.js").PluginTask,
  ): Promise<DocumentView> {
    this.current(revision);
    if (!["ready", "invalid"].includes(this.status) || this.saving || this.conflicts.length)
      throw new OxitoneError(
        ErrorCode.PluginTaskConflict,
        "plugin tasks require an idle project without pending Save or conflicts",
      );
    const previousStatus = this.status;
    const generation = this.begin();
    this.status = "building";
    this.error = undefined;
    this.emit();
    try {
      await this.pluginLifecycle.run(task, this.controller.signal);
      this.check(generation);
      return await this.rebuild();
    } catch (error) {
      this.check(generation);
      this.status = previousStatus;
      this.error = diagnostic(error);
      this.emit();
      throw error;
    }
  }
  installPlugin(revision: number, packageName: string, version?: string): Promise<DocumentView> {
    return this.pluginTask(revision, { kind: "install", packageName, ...(version === undefined ? {} : { version }) });
  }
  upgradePlugin(revision: number, packageName: string, version?: string): Promise<DocumentView> {
    return this.pluginTask(revision, { kind: "upgrade", packageName, ...(version === undefined ? {} : { version }) });
  }
  uninstallPlugin(revision: number, packageName: string): Promise<DocumentView> {
    return this.pluginTask(revision, { kind: "uninstall", packageName });
  }
  repairPlugin(revision: number, packageName: string): Promise<DocumentView> {
    return this.pluginTask(revision, { kind: "repair", packageName });
  }
  close(): void {
    this.generators.close();
    this.recordings.close();
    this.begin();
    this.status = "closed";
    this.emit();
    this.listeners.clear();
  }
}
