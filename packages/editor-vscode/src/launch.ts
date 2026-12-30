import { chmod, mkdtemp, rm } from "node:fs/promises";
import { join } from "node:path";
import * as vscode from "vscode";
import type { LinkedSession } from "./linked-session";
import { cliExecutable, launchPaths, projectFile } from "./project-paths";

export async function projectCli(entry: vscode.Uri, cwd: string) {
  const config = vscode.workspace.getConfiguration("oxitone", entry);
  const workspace = vscode.workspace.getWorkspaceFolder(entry);
  return {
    workspace,
    executable: await cliExecutable(config.get<string>("executable", ""), cwd, workspace?.uri.fsPath),
    args: config.get<string[]>("arguments", []),
    preview: config.get<string[]>("previewArguments", []),
  };
}

/** VS Code can cache clean TextDocuments for minutes after their tabs were closed. */
export function canReleaseTask(session: LinkedSession): boolean {
  const { document, buffers, submitting } = session.view;
  if (document?.modified || document?.saving || submitting || session.failure) return false;
  if (buffers.some((buffer) => buffer.conflict || buffer.apply || buffer.text !== buffer.remoteText)) return false;
  if (vscode.workspace.textDocuments.some((doc) => session.owns(doc.uri) && doc.isDirty)) return false;
  // A baseline without an open buffer can be the only remaining record of a dirty backup.
  const cached = new Set(buffers.map((buffer) => buffer.fileName));
  if (Object.keys(session.memory.baselines).some((path) => !cached.has(path))) return false;
  return !vscode.window.tabGroups.all.some((group) =>
    group.tabs.some(({ input }) => {
      if (input instanceof vscode.TabInputText || input instanceof vscode.TabInputCustom)
        return session.owns(input.uri);
      return input instanceof vscode.TabInputTextDiff && (session.owns(input.original) || session.owns(input.modified));
    }),
  );
}

async function selectProject(): Promise<vscode.Uri | undefined> {
  const active = vscode.window.activeTextEditor?.document.uri;
  if (active?.scheme === "file" && projectFile(active.fsPath)) return active;
  const chosen = await vscode.window.showOpenDialog({
    title: "Choose an Oxitone project or TypeScript entry",
    canSelectFiles: true,
    canSelectFolders: true,
    canSelectMany: false,
    filters: { "Oxitone Project": ["oxi", "ts", "mts", "json"] },
  });
  return chosen?.[0];
}

export async function startProject(
  context: vscode.ExtensionContext,
  connect: (socket: string, path: string) => LinkedSession,
  taskFinished: (session: LinkedSession) => void,
  requested?: vscode.Uri,
): Promise<void> {
  if (!vscode.workspace.isTrusted) throw new Error("Trust the workspace before starting a DAW project.");
  const entry = requested ?? (await selectProject());
  if (!entry) return;
  if (entry.scheme !== "file") throw new Error("Choose a local Oxitone project.");
  const paths = await launchPaths(entry.fsPath);
  const unsaved = vscode.workspace.textDocuments.find(
    (doc) => doc.isDirty && doc.uri.scheme === "file" && paths.includes(doc.uri.fsPath),
  );
  if (unsaved) throw new Error("Save " + unsaved.fileName + " first, then continue in the linked sources.");

  const directory = await mkdtemp("/tmp/oxitone-editor-");
  const socket = join(directory, "document");
  const cleanup = () => rm(directory, { recursive: true, force: true });
  let session: LinkedSession | undefined;
  let running: vscode.TaskExecution | undefined;
  let listener: vscode.Disposable | undefined;
  try {
    await chmod(directory, 0o700);
    const cli = await projectCli(entry, paths.cwd);
    const execution = new vscode.ProcessExecution(
      cli.executable,
      [...cli.args, "daw", paths.target, ...cli.preview, "--document-socket", socket],
      { cwd: paths.cwd },
    );
    const task = new vscode.Task(
      { type: "oxitone", socket },
      cli.workspace ?? vscode.TaskScope.Workspace,
      "DAW",
      "Oxitone",
      execution,
    );
    task.presentationOptions = {
      reveal: vscode.TaskRevealKind.Silent,
      focus: false,
      panel: vscode.TaskPanelKind.Dedicated,
      showReuseMessage: false,
    };
    session = connect(socket, entry.fsPath);
    const ended = new Promise<void>((done) => {
      listener = vscode.tasks.onDidEndTask((event) => {
        if (event.execution !== running && event.execution.task.definition.socket !== socket) return;
        listener?.dispose();
        if (session) taskFinished(session);
        void cleanup();
        done();
      });
      context.subscriptions.push(listener);
    });
    running = await vscode.tasks.executeTask(task);
    await Promise.race([
      session.ready(),
      ended.then(() => {
        throw new Error(
          "The DAW stopped before connecting. Check the task terminal and set oxitone.executable if the CLI is not on PATH.",
        );
      }),
    ]);
    const doc = session.view.document;
    const source = doc?.files.find((file) => file.path === paths.linked)?.path ?? doc?.entry;
    if (!source) throw new Error("The DAW session did not publish its entry file.");
    await session.openSource(source);
  } catch (error) {
    if (session && !session.view.document) taskFinished(session);
    if (!running) {
      listener?.dispose();
      await cleanup();
    }
    throw error;
  }
}
