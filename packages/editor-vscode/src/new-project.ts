import { execFile } from "node:child_process";
import { homedir } from "node:os";
import { basename, dirname } from "node:path";
import { promisify } from "node:util";
import * as vscode from "vscode";
import { projectCli } from "./launch";
import { newProjectPath } from "./project-paths";

async function destination(): Promise<vscode.Uri | undefined> {
  const choice = await vscode.window.showQuickPick(
    [
      { label: "Single .oxi file", description: "Music and code in one file", format: "archive" as const },
      { label: "TypeScript folder", description: "Source files for your editor", format: "folder" as const },
    ],
    { title: "New Oxitone Project" },
  );
  if (!choice) return;
  const active = vscode.window.activeTextEditor?.document.uri;
  const folder = (active && vscode.workspace.getWorkspaceFolder(active)) ?? vscode.workspace.workspaceFolders?.[0];
  const root = folder?.uri.scheme === "file" ? folder.uri : vscode.Uri.file(homedir());
  const path = await vscode.window.showSaveDialog({
    title: choice.format === "archive" ? "New Oxitone Project" : "Name the New TypeScript Folder",
    defaultUri: vscode.Uri.joinPath(root, newProjectPath("Untitled", choice.format)),
    saveLabel: "Create and Open",
  });
  if (!path) return;
  if (path.scheme !== "file") throw new Error("Choose a local project location.");
  return vscode.Uri.file(newProjectPath(path.fsPath, choice.format));
}

function creationError(error: unknown): string {
  const failure = error as NodeJS.ErrnoException & { stderr?: string };
  if (failure.code === "ENOENT") return "Install the Oxitone CLI or set oxitone.executable.";
  const last = failure.stderr?.trim().split("\n").at(-1);
  if (last) {
    try {
      const diagnostic = JSON.parse(last);
      if (typeof diagnostic.message === "string") return diagnostic.message;
    } catch {
      // Custom launchers may print plain text instead of a CLI diagnostic.
      return last;
    }
  }
  return "Could not create the project.";
}

/** Only the installed CLI owns the template, compatibility checks and exclusive creation. */
export async function newProject(start: (entry: vscode.Uri) => Promise<void>, requested?: vscode.Uri): Promise<void> {
  if (!vscode.workspace.isTrusted) throw new Error("Trust the workspace before creating an Oxitone project.");
  const entry = requested ?? (await destination());
  if (!entry) return;
  if (entry.scheme !== "file") throw new Error("Choose a local project location.");
  const path = entry.fsPath;
  const cwd = dirname(path);
  await vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title: "Oxitone" }, async (progress) => {
    progress.report({ message: "Creating " + basename(path) });
    const cli = await projectCli(entry, cwd);
    try {
      await promisify(execFile)(cli.executable, [...cli.args, "init", path], { cwd });
    } catch (cause) {
      throw new Error(creationError(cause), { cause });
    }
    progress.report({ message: "Opening " + basename(path) });
    try {
      await start(entry);
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause);
      throw new Error(`Created ${path}. Open it again after resolving the launch error. ${message}`, { cause });
    }
  });
}
