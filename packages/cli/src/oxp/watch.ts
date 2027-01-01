import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { lstat, readdir, realpath } from "node:fs/promises";
import { isAbsolute, join, relative, sep } from "node:path";
import { resolveGlobalPluginDirs, resolveProjectPluginDirs } from "@oxitone/oxp";
import type { DocumentView } from "@oxitone/protocol";
import { workerArguments } from "../runtime.js";
import type { DocumentDispatcher } from "../source/document/document-dispatch.js";
import { parseProjectManifestText } from "../source/files/project-config.js";
import { profiles } from "./sources.js";
import { dueSettings } from "./maintenance.js";
import { cachePath, readSettings, settingsPath } from "./settings.js";

async function identity(path: string) {
  try {
    const s = await lstat(path, { bigint: true });
    return `${s.dev}:${s.ino}:${s.ctimeNs}:${s.size}`;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code;
  }
}

// Probe only direct package names and metadata. This also observes missing directories that appear later.
async function stamp(dir: string, root?: string) {
  try {
    if (root) {
      const rel = relative(await realpath(root), await realpath(dir));
      if (isAbsolute(rel) || rel === ".." || rel.startsWith(".." + sep)) return;
    }
    const files = await readdir(dir, { withFileTypes: true });
    const state = [];
    for (const file of files) {
      if (!file.name.endsWith(".oxp") || (!file.isFile() && !file.isDirectory())) continue;
      const path = join(dir, file.name);
      state.push([file.name, await identity(file.isDirectory() ? join(path, "oxp.json") : path)]);
    }
    return state.sort();
  } catch (error) {
    return (error as NodeJS.ErrnoException).code;
  }
}

async function inventory(root: string, settingsStamp: string | undefined, manifest?: string) {
  const config = manifest ? parseProjectManifestText(manifest, join(root, "oxitone.json")) : undefined;
  const settings = await readSettings().catch(() => undefined);
  const globals = config?.plugins?.resolveGlobal !== false ? resolveGlobalPluginDirs() : [];
  return JSON.stringify(
    await Promise.all([
      ...resolveProjectPluginDirs(root, config).map((dir) => stamp(dir, root)),
      ...globals.map((dir) => stamp(dir)),
      settingsStamp,
      ...profiles(settings).map((s) => identity(cachePath(s))),
    ]),
  );
}

/** Refresh the catalog on the normal Document queue. Do not re-evaluate a song or touch a running graph. */
export class OxpLibraryWatch {
  private readonly id = randomUUID();
  private sequence = 0;
  private view:
    (Pick<DocumentView, "projectRoot" | "sessionId" | "revision"> & { manifest: string | undefined }) | undefined;
  private lastError?: string;
  private previous?: string;
  private closed = false;
  private pending = false;
  private lastSettings: string | undefined;
  private lastCheck = 0;
  private timer?: NodeJS.Timeout;

  constructor(private readonly dispatcher: DocumentDispatcher) {}

  observe(view: DocumentView) {
    const { projectRoot, sessionId, revision, status } = view;
    if (view.saving || status === "building" || status === "closed") {
      this.view = undefined;
      return;
    }
    const manifest = view.files.find((f) => f.path === join(projectRoot, "oxitone.json"))?.text;
    this.view = { projectRoot, sessionId, revision, manifest };
    if (!this.timer) {
      this.timer = setInterval(() => void this.poll(), 2500);
      void this.poll();
    }
  }

  private async poll() {
    const view = this.view;
    if (this.closed || this.pending || !view) return;
    this.pending = true;
    try {
      const settingsStamp = await identity(settingsPath());
      const next = await inventory(view.projectRoot, settingsStamp, view.manifest);
      if (this.closed) return;
      if (this.previous !== undefined && next !== this.previous) {
        const response = await this.dispatcher.submit({
          documentProtocolVersion: "2.0",
          sessionId: view.sessionId,
          requestId: `stream/${this.id}/${++this.sequence}`,
          baseRevision: view.revision,
          operation: { kind: "refreshPlugins" },
        });
        if (!response.accepted) return;
      }
      this.previous = next;
      if (this.lastSettings !== settingsStamp || Date.now() - this.lastCheck >= 3600_000) {
        this.lastSettings = settingsStamp;
        this.lastCheck = Date.now();
        if ((await dueSettings()) && !this.closed) {
          const worker = new URL("./maintenance-worker.js", import.meta.url);
          const child = spawn(process.execPath, workerArguments(worker, settingsPath(), "", process.cwd()), {
            stdio: ["ignore", "ignore", "inherit"],
          });
          child.on("error", (error) => console.error("[OXP] " + String(error)));
          child.unref();
        }
      }
      delete this.lastError;
    } catch (error) {
      const message = String(error);
      if (!this.closed && message !== this.lastError) console.error("[OXP] " + message);
      this.lastError = message;
    } finally {
      this.pending = false;
    }
  }

  close() {
    this.closed = true;
    if (this.timer) clearInterval(this.timer);
    this.view = undefined;
  }
}
