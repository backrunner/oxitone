import { dirname, isAbsolute, join, relative, sep } from "node:path";
import { declaredDependencies, pluginReferences, resolveProjectPluginDirs, withDependency } from "@oxitone/oxp";
import {
  ErrorCode,
  OxitoneError,
  registerVst3OptionsSchema,
  sourceProjectConfigSchema,
  type PluginUiManifest,
  type ProjectEdit,
  type ProjectPluginDependency,
  type RegisterOxpOptions,
  type RegisterPluginOptions,
  type RegisterVst3Options,
} from "@oxitone/protocol";
import type { ProjectEvaluation } from "../eval/project-evaluation.js";
import type { ProjectPluginCatalog } from "./project-plugins.js";
import {
  appendProjectEdit,
  expectProject,
  restoreProject,
  type ProjectEditRegistration,
} from "../editing/project-edit-writer.js";
import { SOURCE_PROJECT_MANIFEST } from "../files/project-config.js";
import {
  canonicalPathSync,
  extractOxpDeclarativeUis,
  mergeOxpPlugins,
  mergePluginUis,
  resolveManifestOxpPlugins,
} from "./oxp-discovery.js";
import { carriedSettings, pluginInSlot } from "./version-switch.js";
import { resolveVst3Host } from "@oxitone/vst3";

export interface PluginAssignment {
  plugin: string;
  owner: string;
  target: "instrument" | "channelInsert" | "busInsert";
  instance?: string | undefined;
}

function stripTrailingOxpUis(currentUis: unknown, prevOxpUis: readonly PluginUiManifest[]): unknown[] {
  const list = Array.isArray(currentUis) ? [...currentUis] : [];
  const prevUnique = mergePluginUis([], prevOxpUis).map((u) => JSON.stringify(u));
  let pi = prevUnique.length - 1;
  while (list.length > 0 && pi >= 0) {
    const tail = JSON.stringify(list[list.length - 1]);
    while (pi >= 0 && prevUnique[pi] !== tail) pi--;
    if (pi >= 0 && prevUnique[pi] === tail) {
      list.pop();
      pi--;
    }
  }
  return list;
}

export async function preparePluginAssignment(
  before: ProjectEvaluation,
  files: ReadonlyMap<string, string>,
  catalog: ProjectPluginCatalog,
  input: PluginAssignment,
  projectRoot?: string,
) {
  const selected = catalog.selection(input.plugin),
    definition = selected.entry;
  const kind = input.target === "instrument" ? "instrument" : "effect";
  const matchesSlot =
    kind === "instrument"
      ? definition.kind === "instrument"
      : definition.kind === "effect" || definition.kind === "visualizer";
  if (!matchesSlot) throw new OxitoneError(ErrorCode.EditScopeConflict, "Plugin type does not match the selected slot");
  const project = restoreProject(before);
  const owners = input.target === "busInsert" ? project.mixerChannels : project.channels;
  const index = owners.findIndex((owner) => owner.id === input.owner);
  const owner = owners[index];
  if (!owner) throw new OxitoneError(ErrorCode.EditTargetMissing, "Plugin owner no longer exists");
  const slot =
    input.instance === undefined ? undefined : owner.effectInstances.findIndex((i) => i.id === input.instance);
  if (kind === "effect" && slot === -1)
    throw new OxitoneError(ErrorCode.EditTargetMissing, "Plugin instance no longer exists");
  const config = {
    pluginId: definition.pluginId,
    pluginVersion: definition.pluginVersion,
    ...carriedSettings(pluginInSlot(owner, kind, slot), definition),
    ...(selected.vst3Info?.configuration ? { state: selected.vst3Info.configuration } : {}),
  };
  const edit: ProjectEdit =
    kind === "instrument"
      ? { kind, index, config }
      : {
          kind,
          owner: input.target === "busInsert" ? "bus" : "channel",
          index,
          ...(slot === undefined ? {} : { slot }),
          config,
        };
  project.configure(edit);
  let registration: ProjectEditRegistration | undefined;
  let workingFiles: ReadonlyMap<string, string> = files;
  let manifestUpdated = false;
  const isOxp = definition.source === "oxp-project" || definition.source === "oxp-global";
  const manifestPath = projectRoot ? join(projectRoot, SOURCE_PROJECT_MANIFEST) : undefined;
  const registered = before.frame.plugins?.find(
    (p) => p.manifest.pluginId === definition.pluginId && p.manifest.pluginVersion === definition.pluginVersion,
  );
  if (isOxp) {
    if (!definition.oxpPath || !definition.sha256)
      throw new OxitoneError(ErrorCode.PluginManifestMismatch, "Verified OXP registration metadata is missing");
    if (manifestPath && files.has(manifestPath)) {
      const currentManifest = sourceProjectConfigSchema.parse(JSON.parse(files.get(manifestPath)!));
      const scope = definition.source === "oxp-global" ? "global" : "project";
      const sha256 = definition.sha256.toLowerCase();
      const existingDep = declaredDependencies(currentManifest, definition.pluginId).find(
        (dep) => dep.sha256?.toLowerCase() === sha256,
      );
      let customPath = existingDep?.path;
      if (scope === "project" && projectRoot && !customPath) {
        const canonicalOxp = canonicalPathSync(definition.oxpPath);
        const searchDirs = resolveProjectPluginDirs(projectRoot, currentManifest).map((d) => canonicalPathSync(d));
        if (!searchDirs.includes(canonicalPathSync(dirname(canonicalOxp)))) {
          const rel = relative(canonicalPathSync(projectRoot), canonicalOxp);
          if (rel && !isAbsolute(rel) && !rel.startsWith("..")) {
            customPath = rel.split(sep).join("/");
          }
        }
      }
      const nextDep: ProjectPluginDependency = {
        version: `^${definition.pluginVersion}`,
        scope,
        ...(customPath ? { path: customPath } : {}),
        sha256: definition.sha256,
        ...(existingDep?.targets ? { targets: existingDep.targets } : {}),
      };
      // Other parts may still play another version, so its lock stays until nothing uses it.
      const nextManifest = withDependency(currentManifest, definition, nextDep, {
        before: pluginReferences(before.frame.snapshot),
        after: pluginReferences(project.snapshot()),
      });
      const updated = new Map(files);
      updated.set(manifestPath, `${JSON.stringify(nextManifest, null, 2)}\n`);
      workingFiles = updated;
      manifestUpdated = true;
    } else {
      const targetKey = canonicalPathSync(definition.oxpPath);
      const existingOxp = (before.frame.oxpPlugins ?? []).find((p) => canonicalPathSync(p.path) === targetKey);
      if (existingOxp) {
        if (
          existingOxp.expectedOxpHash &&
          existingOxp.expectedOxpHash.toLowerCase() !== definition.sha256.toLowerCase()
        ) {
          throw new OxitoneError(
            ErrorCode.PluginManifestMismatch,
            "This OXP plugin is already registered with a different hash",
          );
        }
      } else {
        const oxpReg: RegisterOxpOptions = {
          path: definition.oxpPath,
          expectedOxpHash: definition.sha256,
          ...(selected.oxpRegistration?.expectedBinaryHash
            ? { expectedBinaryHash: selected.oxpRegistration.expectedBinaryHash }
            : {}),
        };
        registration = {
          oxpRegistration: oxpReg,
          preserveAbsolute: definition.source === "oxp-global",
          ...(before.frame.allowPlugins === "any" ? { allowPlugins: "any" as const } : {}),
        };
      }
    }
  } else if (definition.source === "vst3") {
    if (!selected.vst3Info || !selected.vst3Source || !definition.sha256)
      throw new OxitoneError(ErrorCode.PluginConfigInvalid, "VST3 inspection metadata is unavailable");
    if (
      !before.frame.vst3Plugins.some(
        (p) =>
          p.source.classId.toLowerCase() === selected.vst3Source!.classId.toLowerCase() &&
          p.source.expectedHash === definition.sha256,
      )
    ) {
      const vst3Reg: RegisterVst3Options = {
        registrationVersion: 1,
        source: {
          ...selected.vst3Source,
          expectedHash: definition.sha256,
          allowPlugins: before.frame.allowPlugins ?? "signed-only",
        },
        metadata: { ...selected.vst3Info, configuration: null },
        helperPath: await resolveVst3Host({}),
      };
      registration = vst3Reg;
    }
  } else if (definition.source !== "builtin" && !registered) {
    if (!selected.registration || !definition.sha256)
      throw new OxitoneError(ErrorCode.PluginManifestMismatch, "Verified plugin registration is missing");
    const legacyReg: RegisterPluginOptions = {
      ...selected.registration,
      libraryPath: selected.sourceLibraryPath ?? selected.registration.libraryPath,
      expectedHash: definition.sha256,
    };
    registration = legacyReg;
  }
  if (!isOxp && registered && definition.sha256 !== registered.expectedHash)
    throw new OxitoneError(
      ErrorCode.PluginManifestMismatch,
      "This plugin version is already registered from a different library",
    );
  const written = appendProjectEdit(before, workingFiles, "configure", edit, registration);
  let oxpPlugins = before.frame.oxpPlugins ?? [];
  let pluginUis = before.frame.pluginUis;
  if (manifestUpdated && projectRoot) {
    const prevManifestOxp = await resolveManifestOxpPlugins(projectRoot, files, before.frame.snapshot);
    const prevManifestPaths = new Set(prevManifestOxp.oxpPlugins.map((p) => canonicalPathSync(p.path)));
    const codeOxp = oxpPlugins.filter((p) => !prevManifestPaths.has(canonicalPathSync(p.path)));
    const codeOxpUis = await extractOxpDeclarativeUis(codeOxp);
    const pureCodeUis = stripTrailingOxpUis(pluginUis, [...prevManifestOxp.pluginUis, ...codeOxpUis]);
    const nextManifestOxp = await resolveManifestOxpPlugins(projectRoot, written.files, project.snapshot());
    oxpPlugins = mergeOxpPlugins(nextManifestOxp.oxpPlugins, codeOxp);
    pluginUis = mergePluginUis(pureCodeUis, [...nextManifestOxp.pluginUis, ...codeOxpUis]);
  } else if (written.oxpRegistration) {
    oxpPlugins = mergeOxpPlugins(oxpPlugins, [written.oxpRegistration]);
    pluginUis = mergePluginUis(pluginUis, await extractOxpDeclarativeUis([written.oxpRegistration]));
  }
  const expectedFrame = {
    ...before.frame,
    oxpPlugins,
    pluginUis,
    ...(written.registration ? { plugins: [...(before.frame.plugins ?? []), written.registration] } : {}),
    ...(written.vst3Registration
      ? { vst3Plugins: [...before.frame.vst3Plugins, registerVst3OptionsSchema.parse(written.vst3Registration)] }
      : {}),
  };
  return {
    before: { ...before, reads: [...before.reads, ...selected.reads] },
    expected: expectProject(project),
    expectedFrame,
    files: written.files,
  };
}
