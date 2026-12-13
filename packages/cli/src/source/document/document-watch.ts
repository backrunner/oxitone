import { statSync, watch, type FSWatcher } from "node:fs";
import { dirname, resolve } from "node:path";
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
          schedule();
        });
    }, 120);
  };
  const unsubscribe = document.subscribe(() => {
    const view = document.view;
    if (closed || view.status === "closed") return;
    const directories = new Map<string, Set<string>>();
    for (const input of [fileName, ...document.dependencyPaths]) {
      const path = resolve(input),
        directory = dirname(path);
      if (!directories.has(directory)) directories.set(directory, new Set());
      directories.get(directory)!.add(path);
    }
    for (const path of identities.keys()) if (!directories.get(dirname(path))?.has(path)) identities.delete(path);
    for (const files of directories.values())
      for (const path of files) if (!identities.has(path)) identities.set(path, fileIdentity(path));
    for (const [directory, current] of watchers)
      if (!directories.has(directory)) {
        current.watcher.close();
        watchers.delete(directory);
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
        renamedDirectories.add(directory);
      } catch (error) {
        onError(error);
      }
    }
    schedule();
  });
  return () => {
    closed = true;
    unsubscribe();
    if (timer) clearTimeout(timer);
    for (const { watcher } of watchers.values()) watcher.close();
    watchers.clear();
  };
}
