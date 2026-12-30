import { basename, isAbsolute } from "node:path";
import { canReleaseTask, startProject } from "./launch";
import { newProject } from "./new-project";
import { isSource, modulePath, sourceOptions, suggestedModule } from "./project-paths";
import * as vscode from "vscode";
import { SourceFileSystem } from "./filesystem";
import { OxitoneLanguageSupport } from "./language";
import { LinkedSession, type SessionMemory } from "./linked-session";
import { ConflictReview, Presentation } from "./presentation";
import { connectionId, scheme } from "./uris";

export function activate(context: vscode.ExtensionContext): void {
  const sessions = new Map<string, LinkedSession>();
  const finished = new Set<LinkedSession>();
  const presentation = new Presentation(sessions),
    conflicts = new ConflictReview(),
    language = new OxitoneLanguageSupport(sessions);
  const fileSystem = new SourceFileSystem(sessions);
  let persistence: ReturnType<typeof setTimeout> | undefined;
  const remember = () =>
    context.workspaceState.update(
      "sessions",
      [...sessions.values()].map((session) => session.memory),
    );
  const changed = () => {
    // Only a task we launched has a known lifetime. A manually connected socket
    // can come back with another service, even after a long disconnect.
    for (const session of finished) {
      if (!canReleaseTask(session)) continue;
      finished.delete(session);
      sessions.delete(session.id);
      session.dispose();
    }
    presentation.refresh();
    language.refresh();
    if (persistence) clearTimeout(persistence);
    persistence = setTimeout(() => {
      void remember();
    }, 100);
  };
  function connect(
    socket: string,
    memory: SessionMemory = { socket, baselines: {} },
    launchPath?: string,
  ): LinkedSession {
    if (!vscode.workspace.isTrusted) throw new Error("Trust the workspace before evaluating Oxitone source.");
    if (!isAbsolute(socket) || Buffer.byteLength(socket) >= 104)
      throw new Error("Use an absolute local Unix document socket path shorter than 104 bytes.");
    const id = connectionId(socket),
      existing = sessions.get(id);
    if (existing) return existing;
    if (sessions.size >= 8) throw new Error("Disconnect an unused DAW session before opening another (limit: 8).");
    const session = new LinkedSession(id, memory, changed, launchPath);
    sessions.set(id, session);
    changed();
    return session;
  }
  async function choose(): Promise<LinkedSession | undefined> {
    const active = vscode.window.activeTextEditor?.document.uri;
    if (active?.scheme === scheme && sessions.has(active.authority)) return sessions.get(active.authority);
    if (sessions.size === 1) return sessions.values().next().value;
    const item = await vscode.window.showQuickPick(
      [...sessions.values()].map((session) => ({
        label: basename(session.projectPath),
        description: session.projectPath,
        session,
      })),
      { title: "Choose Oxitone session" },
    );
    return item?.session;
  }
  async function openSource(item?: { session: LinkedSession; fileName: string }): Promise<void> {
    if (item?.session && item.fileName) {
      await item.session.openSource(item.fileName);
      return;
    }
    const session = await choose();
    if (!session) return;
    await session.ready();
    const doc = session.view.document;
    if (!doc) return;
    const source = await vscode.window.showQuickPick(sourceOptions(doc), { title: "Open linked TypeScript source" });
    if (source) await session.openSource(source.path);
  }
  function command(name: string, action: (...args: never[]) => unknown): void {
    context.subscriptions.push(
      vscode.commands.registerCommand(name, async (...args) => {
        try {
          return await action(...(args as never[]));
        } catch (error) {
          void vscode.window.showErrorMessage(`Oxitone: ${error instanceof Error ? error.message : String(error)}`);
          throw error;
        }
      }),
    );
  }
  command("oxitone.connect", async (socket?: string) => {
    socket ??= await vscode.window.showInputBox({
      title: "Connect to Oxitone DAW",
      prompt: "Document socket path printed by oxitone daw",
      placeHolder: "/tmp/oxitone-preview-…/document",
    });
    if (!socket) return;
    const session = connect(socket);
    await session.ready();
    const target = session.view.document?.entry ?? session.view.document?.files[0]?.path;
    if (target) await session.openSource(target);
  });
  function forget(session: LinkedSession): void {
    finished.delete(session);
    session.dispose();
    sessions.delete(session.id);
    changed();
  }
  function taskFinished(session: LinkedSession): void {
    if (sessions.get(session.id) !== session) return;
    finished.add(session);
    changed();
  }
  const start = (entry?: vscode.Uri) =>
    startProject(context, (socket, path) => connect(socket, undefined, path), taskFinished, entry);
  command("oxitone.start", start);
  command("oxitone.newProject", (entry?: vscode.Uri) => newProject(start, entry));
  command("oxitone.openSource", openSource);
  command("oxitone.createSourceFile", async (requestedPath?: string) => {
    const session = await choose();
    if (!session) return;
    await session.ready();
    const project = session.view.document;
    if (!project) throw new Error("The DAW session is disconnected.");
    const input =
      requestedPath ??
      (await vscode.window.showInputBox({
        title: "Create Oxitone TypeScript source",
        prompt: "A file name goes next to the entry. Paths are relative to the project folder.",
        value: suggestedModule(project),
        validateInput: (value) => (isSource(value) ? undefined : "Use a .ts or .mts source file"),
      }));
    if (!input) return;
    const fileName = modulePath(project, input);
    await session.createFile(fileName);
    await session.openSource(fileName);
  });
  command("oxitone.renameSourceFile", async (item?: { session?: LinkedSession; fileName?: string }) => {
    const session = item?.session ?? (await choose());
    if (!session) return;
    await session.ready();
    const project = session.view.document;
    if (!project) throw new Error("The DAW session is disconnected.");
    const from =
      item?.fileName ??
      (await vscode.window.showQuickPick(sourceOptions(project, true), { title: "Select TypeScript source to rename" }))
        ?.path;
    if (!from) return;
    const next = await vscode.window.showInputBox({
      title: "Rename Oxitone TypeScript source",
      prompt: "A file name stays in this folder. Paths are relative to the project folder.",
      value: basename(from),
      validateInput: (value) => (isSource(value) ? undefined : "Use a .ts or .mts source file"),
    });
    if (!next) return;
    const to = modulePath(project, next, from);
    await session.renameFile(from, to);
    await session.openSource(to);
  });
  command("oxitone.deleteSourceFile", async (item?: { session?: LinkedSession; fileName?: string }) => {
    const session = item?.session ?? (await choose());
    if (!session) return;
    await session.ready();
    const project = session.view.document;
    if (!project) throw new Error("The DAW session is disconnected.");
    const fileName =
      item?.fileName ??
      (await vscode.window.showQuickPick(sourceOptions(project, true), { title: "Select TypeScript source to delete" }))
        ?.path;
    if (!fileName) return;
    await session.deleteFile(fileName);
  });
  command("oxitone.installPlugin", async () => {
    const session = await choose();
    if (!session) return;
    const input = await vscode.window.showInputBox({
      title: "Install Oxitone Plugin Package",
      prompt: "npm package name, optionally followed by @version",
      placeHolder: "@acme/synth@1.2.3",
    });
    if (!input) return;
    const match = input.match(
      /^(?:(@[a-z0-9][a-z0-9._-]*\/)?)((?:[a-z0-9][a-z0-9._-]*))(?:@([a-zA-Z0-9][a-zA-Z0-9._+~-]*))?$/,
    );
    if (!match) throw new Error("Enter a valid npm package name and optional version");
    await session.installPlugin(`${match[1] ?? ""}${match[2]}`, match[3]);
  });
  command("oxitone.save", async () => {
    const session = await choose();
    if (!session) return;
    await session.save();
    for (const document of vscode.workspace.textDocuments)
      if (session.owns(document.uri) && document.isDirty && !(await document.save()))
        throw new Error("The linked editor could not finish saving.");
  });
  for (const kind of ["undo", "redo"] as const)
    command(`oxitone.${kind}`, async () => {
      const session = await choose();
      if (session) {
        await session.flush();
        await session.editor.command(kind);
      }
    });
  command("oxitone.resolveConflict", async () => {
    const session = await choose();
    if (session) await conflicts.review(session);
  });
  command("oxitone.disconnect", async () => {
    const session = await choose();
    if (!session) return;
    if (
      session.view.document?.modified ||
      vscode.workspace.textDocuments.some((document) => session.owns(document.uri) && document.isDirty)
    )
      throw new Error("Save or resolve pending edits before disconnecting.");
    if (vscode.workspace.textDocuments.some((document) => session.owns(document.uri)))
      throw new Error("Close this session's linked source editors before disconnecting.");
    forget(session);
  });
  context.subscriptions.push(
    fileSystem,
    presentation,
    conflicts,
    language,
    vscode.workspace.registerFileSystemProvider(scheme, fileSystem, { isCaseSensitive: true }),
    vscode.workspace.registerTextDocumentContentProvider("oxitone-review", conflicts),
    vscode.window.registerTreeDataProvider("oxitone.sources", presentation),
    vscode.window.onDidChangeActiveTextEditor(() => presentation.refresh()),
    vscode.window.tabGroups.onDidChangeTabs(() => {
      if (finished.size) changed();
    }),
    vscode.window.registerUriHandler({
      handleUri: async (uri) => {
        const socket = new URLSearchParams(uri.query).get("socket");
        if (uri.path === "/connect" && socket) await vscode.commands.executeCommand("oxitone.connect", socket);
      },
    }),
    new vscode.Disposable(() => {
      if (persistence) clearTimeout(persistence);
      void remember();
      for (const session of sessions.values()) session.dispose();
    }),
  );
  if (vscode.workspace.isTrusted)
    for (const memory of context.workspaceState.get<SessionMemory[]>("sessions", [])) {
      try {
        connect(memory.socket, memory);
      } catch {
        /* Invalid cached endpoints remain disconnected. */
      }
    }
}
