import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import * as vscode from "vscode";
import { EditorConnection } from "@oxitone/cli/editor";

type Wait = (check: () => boolean, label: string) => Promise<void>;

async function checkDiagnostics(
  entry: vscode.TextDocument,
  helper: vscode.TextDocument,
  peer: EditorConnection,
  until: Wait,
): Promise<void> {
  const editor = await vscode.window.showTextDocument(helper);
  const original = helper.getText();
  const replace = (text: string) =>
    editor.edit((edit) =>
      edit.replace(new vscode.Range(helper.positionAt(0), helper.positionAt(helper.getText().length)), text),
    );
  const issues = (document: vscode.TextDocument) =>
    vscode.languages
      .getDiagnostics(document.uri)
      .filter((item) => item.source === "ts" || item.source?.toLowerCase().startsWith("oxitone"));
  const bad = "export const first = /* 🎵 */ ;";
  assert(await replace("// 鼓点\n" + bad + "\n"));
  const only = (source: string) => issues(helper).length === 1 && issues(helper)[0]?.source === source;
  await until(() => peer.view?.status === "invalid" && only("ts"), "one syntax error with TypeScript validation");
  const diagnostics = issues(helper);
  assert.equal(diagnostics.length, 1);
  assert.equal(diagnostics[0]!.range.start.line, 1);
  assert.equal(diagnostics[0]!.range.start.character, bad.indexOf(";"));
  assert.equal(diagnostics[0]!.message, "Expression expected.");
  assert.equal(issues(entry).length, 0);
  const config = vscode.workspace.getConfiguration("typescript");
  try {
    await config.update("validate.enable", false, vscode.ConfigurationTarget.Global);
    await until(() => only("oxitone"), "document service marks the error when TS validation is off");
    assert(issues(helper)[0]!.range.start.isEqual(diagnostics[0]!.range.start));
    assert.equal(issues(helper)[0]!.message, diagnostics[0]!.message);
  } finally {
    await config.update("validate.enable", undefined, vscode.ConfigurationTarget.Global);
  }
  await until(() => only("ts"), "no duplicate after turning TS validation back on");
  assert(await replace(original));
  await until(() => peer.view?.status === "ready" && issues(helper).length === 0, "repair clears the error");
  await vscode.window.showTextDocument(entry);
}

export async function finishTask(task: vscode.TaskExecution, until: Wait): Promise<void> {
  const uri = vscode.window.activeTextEditor?.document.uri;
  await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  task.terminate();
  await until(() => !vscode.tasks.taskExecutions.includes(task), "previous DAW task exits");
  if (uri?.scheme === "oxitone") {
    await until(() => vscode.window.tabGroups.all.every((group) => !group.tabs.length), "saved linked tabs closed");
    await assert.rejects(Promise.resolve(vscode.workspace.fs.readFile(uri)), /Connect to this Oxitone DAW session/);
  }
}

async function checkNewPattern(entry: vscode.TextDocument, peer: EditorConnection, until: Wait) {
  const created = await peer.request({ kind: "project", edit: { kind: "createPattern", lengthBeats: 4 } });
  assert(created.accepted, created.error?.message);
  const pattern = () =>
    peer.view?.sites.find((s) => s.patternId === peer.view?.arrangementOrder?.patterns[1] && s.scope === "definition");
  await until(() => entry.getText().includes("notes: []") && pattern()?.references === 0, "new empty Pattern");
  const note = { pitch: 48, start: 0, duration: 1, velocity: 0.8 };
  const drawn = await peer.request({ kind: "notes", site: pattern()!.handle, edits: [{ insert: note }] });
  assert(drawn.accepted, drawn.error?.message);
  await until(() => entry.getText().includes("pitch: 48"), "a note drawn before placement reaches VS Code");
  const editor = await vscode.window.showTextDocument(entry);
  const before = entry.getText();
  const offset = before.indexOf("pitch: 48") + "pitch: ".length;
  assert(
    await editor.edit((edit) =>
      edit.replace(new vscode.Range(entry.positionAt(offset), entry.positionAt(offset + 2)), "51"),
    ),
  );
  await until(
    () => peer.view?.status === "ready" && pattern()?.outputs[0]?.note.pitch === 51,
    "hand edit reaches the unplaced Pattern",
  );
  const { select, note: expected } = pattern()!.outputs[0]!;
  const moved = await peer.request({
    kind: "notes",
    site: pattern()!.handle,
    edits: [{ select, expect: expected, set: { pitch: 54 } }],
  });
  assert(moved.accepted, moved.error?.message);
  const after = before.replace("pitch: 48", "pitch: 54");
  await until(() => entry.getText() === after, "the second DAW edit only changes that pitch");
  return after;
}

export async function checkStarter(root: string, until: Wait): Promise<void> {
  const cli = (...args: string[]) =>
    execFileSync(process.env.OXITONE_TEST_NODE!, [process.env.OXITONE_TEST_CLI!, ...args]);
  const installed = join(root, "node_modules/.bin/oxitone");
  await mkdir(dirname(installed), { recursive: true });
  const entryUrl = pathToFileURL(process.env.OXITONE_TEST_CLI!).href;
  await writeFile(installed, `#!/usr/bin/env node\nimport(${JSON.stringify(entryUrl)});\n`, { mode: 0o755 });
  for (const packed of [false, true]) {
    const project = join(root, packed ? "新歌.oxi" : "New song");
    const create = () =>
      Promise.resolve(vscode.commands.executeCommand("oxitone.newProject", vscode.Uri.file(project)));
    await create();
    const task = vscode.tasks.taskExecutions.find((execution) => execution.task.name === "DAW")!;
    assert(task, "the new project launches a DAW task");
    const peer = new EditorConnection(task.task.definition.socket, () => {});
    try {
      const execution = task.task.execution;
      assert(execution instanceof vscode.ProcessExecution);
      assert.equal(execution.process, installed, "the default launcher uses the workspace CLI directly");
      assert.equal(execution.args[0], "daw");
      const entry = vscode.window.activeTextEditor!;
      assert.equal(entry.document.uri.scheme, "oxitone");
      assert(entry.document.uri.path.endsWith("/src/song.ts"));
      assert(entry.document.getText().includes("setTempo(120)"));
      await until(() => peer.view?.status === "ready", "starter document ready");
      assert.equal(peer.view?.archivePath, packed ? project : undefined);
      const beat = entry.document.getText().indexOf("120");
      assert(
        await entry.edit((edit) =>
          edit.replace(new vscode.Range(entry.document.positionAt(beat), entry.document.positionAt(beat + 3)), "135"),
        ),
      );
      // Create immediately after editing, so the client must flush the previous tab first.
      await vscode.commands.executeCommand("oxitone.createSourceFile", "beat.ts");
      const module = vscode.window.activeTextEditor!;
      assert.equal(module.document.uri.path, join(dirname(entry.document.uri.path), "beat.ts"));
      assert.equal(module.document.uri.authority, entry.document.uri.authority);
      assert(peer.view?.files.some((file) => file.text.includes("setTempo(135)")));
      const helper = "export const first = 66;\n";
      assert(await module.edit((edit) => edit.insert(new vscode.Position(0, 0), helper)));
      const song = await vscode.window.showTextDocument(entry.document);
      const next =
        'import { first } from "./beat.js";\n' + entry.document.getText().replace("pitch: 60", "pitch: first");
      assert(
        await song.edit((edit) =>
          edit.replace(
            new vscode.Range(entry.document.positionAt(0), entry.document.positionAt(entry.document.getText().length)),
            next,
          ),
        ),
      );
      await until(
        () =>
          peer.view?.status === "ready" &&
          peer.view.sites.some((site) => site.outputs.some((output) => output.note.pitch === 66)),
        "unsaved linked helper updates the new song",
      );
      await checkDiagnostics(entry.document, module.document, peer, until);
      const response = await peer.request({ kind: "project", edit: { kind: "tempo", bpm: 146 } });
      assert(response.accepted, response.error?.message);
      await until(() => entry.document.getText().includes("setTempo(146)"), "DAW writes original tempo in VS Code");
      assert.equal(entry.document.getText(), next.replace("135", "146"));
      const written = await checkNewPattern(entry.document, peer, until);
      await vscode.commands.executeCommand("oxitone.save");
      assert(!entry.document.isDirty && !module.document.isDirty && !peer.view?.modified);
      const source = packed ? join(root, "unpacked") : project;
      if (packed) cli("unpack", project, "-o", source);
      assert(!existsSync(join(source, "node_modules")));
      assert(!existsSync(join(source, "pnpm-lock.yaml")));
      assert.equal(await readFile(join(source, "src/song.ts"), "utf8"), written);
      assert.equal(await readFile(join(source, "src/beat.ts"), "utf8"), helper);
    } finally {
      peer.close();
      await finishTask(task, until);
    }
    const savedFile = packed ? project : join(project, "src/song.ts");
    const saved = await readFile(savedFile);
    await assert.rejects(create(), /already exists|empty directory/);
    assert.deepEqual(await readFile(savedFile), saved);
    assert(!vscode.tasks.taskExecutions.some((execution) => execution.task.name === "DAW"));
    if (!packed) {
      const dirty = await vscode.window.showTextDocument(vscode.Uri.file(join(project, "oxitone.json")));
      assert(await dirty.edit((edit) => edit.insert(new vscode.Position(0, 0), " ")));
      await assert.rejects(
        Promise.resolve(vscode.commands.executeCommand("oxitone.start", vscode.Uri.file(savedFile))),
        /Save .*oxitone\.json first/,
      );
      assert(await dirty.document.save());
      await vscode.commands.executeCommand("oxitone.start", vscode.Uri.file(join(project, "src/beat.ts")));
      const reopened = vscode.tasks.taskExecutions.find((execution) => execution.task.name === "DAW")!;
      assert(reopened);
      const linked = vscode.window.activeTextEditor!.document;
      assert.equal(linked.uri.scheme, "oxitone");
      assert.equal(linked.uri.path, join(project, "src/beat.ts"));
      assert.equal(linked.getText(), "export const first = 66;\n");
      await finishTask(reopened, until);
    }
  }
  console.log(
    "PASS VS Code starter projects, module diagnostics and repair, unplaced Pattern edits and folder/archive Save",
  );
}
