import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import ts from "typescript";
import { evaluateSourceProject } from "../../src/source/eval/project-evaluation.js";
import { SourceOwnership } from "../../src/source/files/ownership.js";
import { writeParameterAutomation } from "../../src/source/editing/parameter-automation-writer.js";
import { assertArrangement } from "../../src/source/editing/arrangement-writer.js";

it.each(["channelInsert", "busInsert"] as const)("writes an editable host-mix clip for a %s", async (kind) => {
  const root = await mkdtemp(join(tmpdir(), "oxi-mix-automation-"));
  try {
    await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
    await symlink(
      fileURLToPath(new URL("../../../core", import.meta.url)),
      join(root, "node_modules/@oxitone/core"),
      "dir",
    );
    const entry = join(root, "song.ts");
    const config = JSON.stringify({ pluginId: "oxitone.delay", pluginVersion: "1.0.0", parameters: {}, mix: 0.4 });
    let text = `import { Project } from '@oxitone/core';
const project = new Project({ seed: 7 });
${kind === "channelInsert" ? `project.addChannel({ effectChain: [${config}] });` : `project.addMixerChannel({ name: 'Echo', inserts: [${config}] });`}
export default project;
`;
    await writeFile(entry, text);
    const ownership = await SourceOwnership.open([root], [entry]);
    const evaluate = (text: string) =>
      evaluateSourceProject(entry, new Map([[entry, text]]), ownership, new AbortController().signal);
    let before = await evaluate(text);
    for (let pass = 0; pass < 2; pass++) {
      const owners = kind === "channelInsert" ? before.frame.snapshot.channels : before.frame.snapshot.mixerChannels;
      const owner = owners.find((o) => ("effectChain" in o ? o.effectChain : o.inserts)?.length)!;
      const order = kind === "channelInsert" ? before.arrangementOrder.channels : before.arrangementOrder.mixerChannels;
      const candidate = writeParameterAutomation(before, new Map([[entry, text]]), {
        target: { kind, index: order.indexOf(owner.id), slot: 0, pluginId: "oxitone.delay", pluginVersion: "1.0.0" },
        scope: "effectHost",
        parameter: "mix",
        value: 0.4,
        startBeat: 0,
        durationBeats: 16,
        trackName: "Delay mix",
      });
      text = candidate.files.get(entry)!;
      const after = await evaluate(text);
      assertArrangement(before.frame.snapshot, candidate.expected, after);
      expect(text).toMatch(/\.host\s*\.param\("mix"\)\s*\.automate\(/);
      const lanes = after.frame.snapshot.automation;
      expect(lanes).toHaveLength(pass + 1);
      for (const lane of lanes) {
        expect(lane.target).toMatchObject({ parameterId: "mix", scope: "effectHost" });
        expect(after.automationSites.some((site) => site.scope === "definition" && site.lanes.includes(lane.id))).toBe(
          true,
        );
      }
      const options: ts.CompilerOptions = {
        strict: true,
        noUncheckedIndexedAccess: true,
        noEmit: true,
        skipLibCheck: true,
        target: ts.ScriptTarget.ESNext,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.Bundler,
        types: [],
      };
      const host = ts.createCompilerHost(options);
      const getSourceFile = host.getSourceFile.bind(host);
      host.getSourceFile = (path, language, onError, create) =>
        path === entry
          ? ts.createSourceFile(path, text, language, true)
          : getSourceFile(path, language, onError, create);
      const program = ts.createProgram([entry], options, host);
      expect(
        ts
          .getPreEmitDiagnostics(program)
          .filter((d) => d.file?.fileName === entry)
          .map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n")),
      ).toEqual([]);
      before = after;
    }
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

it("emits strict-typecheckable source for instrument, plugin, host bypass, dotted, and step clips", async () => {
  const root = await mkdtemp(join(tmpdir(), "oxi-univ-automation-"));
  try {
    await mkdir(join(root, "node_modules/@oxitone"), { recursive: true });
    await symlink(
      fileURLToPath(new URL("../../../core", import.meta.url)),
      join(root, "node_modules/@oxitone/core"),
      "dir",
    );
    const entry = join(root, "song.ts");
    let text = `import { Project, effect } from '@oxitone/core';
const project = new Project({ seed: 7 });
project.addChannel({ effectChain: [effect("pitchShifter", { mode: 0 })] });
export default project;
`;
    await writeFile(entry, text);
    const ownership = await SourceOwnership.open([root], [entry]);
    const evaluate = (src: string) =>
      evaluateSourceProject(entry, new Map([[entry, src]]), ownership, new AbortController().signal);
    let before = await evaluate(text);
    const ch = before.frame.snapshot.channels[0]!;
    const chIdx = before.arrangementOrder.channels.indexOf(ch.id);
    const edits = [
      {
        target: { kind: "instrument" as const, index: chIdx, pluginId: ch.instrument.pluginId, pluginVersion: "1.0.0" },
        scope: "plugin" as const,
        parameter: "oscA.wavetable",
        value: 0.5,
        interpolation: "step" as const,
        startBeat: 0,
        durationBeats: 8,
        trackName: "Wavetable oscA",
      },
      {
        target: {
          kind: "channelInsert" as const,
          index: chIdx,
          slot: 0,
          pluginId: "oxitone.pitch-shifter",
          pluginVersion: "1.0.0",
        },
        scope: "plugin" as const,
        parameter: "mode",
        value: 0.5,
        interpolation: "step" as const,
        startBeat: 0,
        durationBeats: 8,
        trackName: "Pitch mode",
      },
      {
        target: {
          kind: "channelInsert" as const,
          index: chIdx,
          slot: 0,
          pluginId: "oxitone.pitch-shifter",
          pluginVersion: "1.0.0",
        },
        scope: "effectHost" as const,
        parameter: "bypass",
        value: 0,
        interpolation: "step" as const,
        startBeat: 0,
        durationBeats: 8,
        trackName: "Pitch bypass",
      },
    ];
    for (const edit of edits) {
      const candidate = writeParameterAutomation(before, new Map([[entry, text]]), edit);
      text = candidate.files.get(entry)!;
      const after = await evaluate(text);
      assertArrangement(before.frame.snapshot, candidate.expected, after);
      before = after;
    }
    const options: ts.CompilerOptions = {
      strict: true,
      noUncheckedIndexedAccess: true,
      noEmit: true,
      skipLibCheck: true,
      target: ts.ScriptTarget.ESNext,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      types: [],
    };
    const host = ts.createCompilerHost(options);
    const getSourceFile = host.getSourceFile.bind(host);
    host.getSourceFile = (path, language, onError, create) =>
      path === entry ? ts.createSourceFile(path, text, language, true) : getSourceFile(path, language, onError, create);
    const program = ts.createProgram([entry], options, host);
    expect(
      ts
        .getPreEmitDiagnostics(program)
        .filter((d) => d.file?.fileName === entry)
        .map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n")),
    ).toEqual([]);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
