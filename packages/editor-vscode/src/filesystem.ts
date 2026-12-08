import { basename, dirname, relative } from "node:path";
import * as vscode from "vscode";
import type { LinkedSession } from "./linked-session";
import { sourcePath } from "./uris";

/** Linked TS files are served from the Document Service; disk writes remain journaled there. */
export class SourceFileSystem implements vscode.FileSystemProvider, vscode.Disposable {
  private readonly changes = new vscode.EventEmitter<vscode.FileChangeEvent[]>();
  readonly onDidChangeFile = this.changes.event;
  constructor(private readonly sessions: ReadonlyMap<string, LinkedSession>) {}
  watch(): vscode.Disposable {
    return new vscode.Disposable(() => {});
  }
  private session(uri: vscode.Uri): LinkedSession {
    const session = this.sessions.get(uri.authority);
    if (!session || !session.owns(uri))
      throw vscode.FileSystemError.Unavailable("Connect to this Oxitone DAW session first.");
    return session;
  }
  private async text(uri: vscode.Uri): Promise<string> {
    const session = this.session(uri),
      path = sourcePath(uri);
    // Reading the last known baseline allows VS Code to restore its own dirty backups offline.
    if (session.view.state !== "connected") {
      const cached =
        session.view.document?.files.find((file) => file.path === path)?.text ?? session.memory.baselines[path];
      if (cached !== undefined) return cached;
      await session.ready();
    }
    const file = session.view.document?.files.find((file) => file.path === path);
    if (!file) throw vscode.FileSystemError.FileNotFound(uri);
    return file.text;
  }
  async stat(uri: vscode.Uri): Promise<vscode.FileStat> {
    const session = this.session(uri);
    const path = sourcePath(uri);
    const files = session.view.document?.files ?? [];
    const exact = files.find((file) => file.path === path);
    if (exact) {
      return { type: vscode.FileType.File, ctime: 0, mtime: 0, size: Buffer.byteLength(exact.text) };
    }
    const prefix = path.endsWith("/") ? path : `${path}/`;
    if (path === session.view.document?.projectRoot || files.some((file) => file.path.startsWith(prefix))) {
      return { type: vscode.FileType.Directory, ctime: 0, mtime: 0, size: 0 };
    }
    return { type: vscode.FileType.File, ctime: 0, mtime: 0, size: Buffer.byteLength(await this.text(uri)) };
  }
  async readFile(uri: vscode.Uri): Promise<Uint8Array> {
    const text = await this.text(uri);
    this.session(uri).read(sourcePath(uri), text);
    return Buffer.from(text);
  }
  async writeFile(
    uri: vscode.Uri,
    content: Uint8Array,
    options: { create: boolean; overwrite: boolean },
  ): Promise<void> {
    const session = this.session(uri);
    const path = sourcePath(uri);
    const decoded = new TextDecoder("utf-8", { fatal: true }).decode(content);
    const exists = session.view.document?.files.some((file) => file.path === path) ?? false;
    try {
      if (!exists) {
        if (!options.create) throw vscode.FileSystemError.FileNotFound(uri);
        await session.createFile(path, decoded);
        this.changes.fire([{ type: vscode.FileChangeType.Created, uri }]);
        return;
      }
      if (!options.overwrite) throw vscode.FileSystemError.FileExists(uri);
      await session.save(path, decoded);
      this.changes.fire([{ type: vscode.FileChangeType.Changed, uri }]);
    } catch (error) {
      if (error instanceof vscode.FileSystemError) throw error;
      throw vscode.FileSystemError.Unavailable(String(error));
    }
  }
  readDirectory(uri: vscode.Uri): [string, vscode.FileType][] {
    const session = this.session(uri);
    const dir = sourcePath(uri);
    const entries = new Map<string, vscode.FileType>();
    for (const file of session.view.document?.files ?? []) {
      const rel = relative(dir, file.path);
      if (!rel || rel.startsWith("..")) continue;
      const slash = rel.indexOf("/");
      if (slash === -1) entries.set(basename(file.path), vscode.FileType.File);
      else entries.set(rel.slice(0, slash), vscode.FileType.Directory);
    }
    return [...entries.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  }
  async createDirectory(uri: vscode.Uri): Promise<void> {
    const session = this.session(uri);
    try {
      await session.createDirectory(sourcePath(uri));
      this.changes.fire([{ type: vscode.FileChangeType.Created, uri }]);
    } catch (error) {
      throw vscode.FileSystemError.Unavailable(String(error));
    }
  }
  async delete(uri: vscode.Uri): Promise<void> {
    const session = this.session(uri);
    try {
      await session.deleteFile(sourcePath(uri));
      this.changes.fire([{ type: vscode.FileChangeType.Deleted, uri }]);
    } catch (error) {
      throw vscode.FileSystemError.Unavailable(String(error));
    }
  }
  async rename(oldUri: vscode.Uri, newUri: vscode.Uri): Promise<void> {
    const session = this.session(oldUri);
    if (oldUri.authority !== newUri.authority) {
      throw vscode.FileSystemError.NoPermissions("Cannot move files across different Oxitone DAW sessions.");
    }
    try {
      const parent = dirname(sourcePath(newUri));
      if (parent !== dirname(sourcePath(oldUri))) {
        await session.createDirectory(parent);
      }
      await session.renameFile(sourcePath(oldUri), sourcePath(newUri));
      this.changes.fire([
        { type: vscode.FileChangeType.Deleted, uri: oldUri },
        { type: vscode.FileChangeType.Created, uri: newUri },
      ]);
    } catch (error) {
      throw vscode.FileSystemError.Unavailable(String(error));
    }
  }
  dispose(): void {
    this.changes.dispose();
  }
}
