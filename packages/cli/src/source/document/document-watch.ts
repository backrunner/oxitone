import { statSync, watch, type FSWatcher } from "node:fs";
import { dirname, resolve } from "node:path";
import { hasNewSourceEntries, type SourceDirectories } from "../files/source-tree.js";
import { DocumentRevisionChanged } from "./revision-changed.js";

function fileIdentity(path: string): string | undefined {
  try {
    const stat = statSync(path, { bigint: true, throwIfNoEntry: false });
    if (stat) return `${stat.dev}:${stat.ino}:${stat.ctimeNs}:${stat.mtimeNs}:${stat.size}`;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code;
  }
}

interface WatchedDocument {
  readonly view: { readonly status: string; readonly saving?: boolean };
  readonly dependencyPaths: readonly string[];
  readonly sourceDirectories?: SourceDirectories;
  subscribe(listener: () => void): () => void;
  synchronizeDisk(): Promise<unknown>;
}

/** Watch parent directories so atomic editor saves and package file replacements retain their subscriptions. */
export function watchProjectDocument(
  document: WatchedDocument,
  fileName: string,
  onError: (error: unknown) => void,
): () => void {
  const watchers = new Map<string, { watcher: FSWatcher; files: Set<string> }>();
  const renamedDirectories = new Set<string>();
  const identities = new Map<string, string | undefined>();
  let timer: NodeJS.Timeout | undefined;
  let pending = false;
  let active = false;
  let closed = false;
  let watchedSources: SourceDirectories | undefined;
  const canScan = () => {
    if (closed || active) return false;
    const { status, saving } = document.view;
    return !saving && status !== "building" && status !== "closed";
  };
  const schedule = (debounce = false) => {
    if (!pending && !renamedDirectories.size) return;
    if (!canScan()) return;
    if (timer) {
      if (!debounce) return;
      clearTimeout(timer);
    }
    timer = setTimeout(() => {
      timer = undefined;
      if (!canScan()) return;
      // Bun can report only the temporary filename of an atomic save on macOS.
      // Check files in those directories before asking the document to rehash its inputs.
      for (const directory of renamedDirectories) {
        const entries = watchedSources?.get(directory);
        if (entries && hasNewSourceEntries(directory, entries)) pending = true;
        for (const path of watchers.get(directory)?.files ?? []) {
          const next = fileIdentity(path);
          if (identities.get(path) !== next) pending = true;
          identities.set(path, next);
        }
      }
      renamedDirectories.clear();
      if (!pending) return;
      pending = false;
      for (const { files } of watchers.values()) for (const path of files) identities.set(path, fileIdentity(path));
      active = true;
      void document
        .synchronizeDisk()
        .catch((error) => {
          if (closed || document.view.status === "closed") return;
          // A save or edit can invalidate the read after we consumed the only file event.
          if (error instanceof DocumentRevisionChanged) pending = true;
          else onError(error);
        })
        .finally(() => {
          active = false;
          // Empty subdirectories can be created before their first file, without a revision.
          if (!closed && watchedSources !== document.sourceDirectories) refresh();
          schedule();
        });
    }, 120);
  };
  function refresh() {
    const view = document.view;
    if (closed || view.status === "closed") return;
    watchedSources = document.sourceDirectories;
    const directories = new Map<string, Set<string>>();
    for (const directory of watchedSources?.keys() ?? []) directories.set(directory, new Set());
    for (const input of [fileName, ...document.dependencyPaths]) {
      const path = resolve(input),
        directory = dirname(path);
      if (!directories.has(directory)) directories.set(directory, new Set());
      directories.get(directory)!.add(path);
    }
    for (const path of identities.keys()) if (!directories.get(dirname(path))?.has(path)) identities.delete(path);
    for (const files of directories.values())
      for (const path of files) if (!identities.has(path)) identities.set(path, fileIdentity(path));
    let subscriptionsChanged = false;
    for (const [directory, current] of watchers)
      if (!directories.has(directory)) {
        current.watcher.close();
        watchers.delete(directory);
        subscriptionsChanged = true;
      }
    for (const [directory, files] of directories) {
      const current = watchers.get(directory);
      if (current) {
        current.files = files;
        continue;
      }
      try {
        const watcher = watch(directory, (_event, name) => {
          if (name !== null && !watchers.get(directory)?.files.has(resolve(directory, String(name)))) {
            renamedDirectories.add(directory);
            schedule(true);
            return;
          }
          pending = true;
          schedule(true);
        });
        watcher.on("error", onError);
        watchers.set(directory, { watcher, files });
        subscriptionsChanged = true;
      } catch (error) {
        onError(error);
      }
    }
    // On macOS installing another watch can drop queued events for existing
    // directories. Check their pre-scan identities once after the handover.
    if (subscriptionsChanged) for (const directory of watchers.keys()) renamedDirectories.add(directory);
    schedule();
  }
  const unsubscribe = document.subscribe(refresh);
  return () => {
    closed = true;
    unsubscribe();
    if (timer) clearTimeout(timer);
    for (const { watcher } of watchers.values()) watcher.close();
    watchers.clear();
  };
}
