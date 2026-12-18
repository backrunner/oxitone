import { spawn } from "node:child_process";
import { access, chmod, mkdtemp, rm } from "node:fs/promises";
import { constants, existsSync } from "node:fs";
import { createRequire } from "node:module";
import type { Socket } from "node:net";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import type { PreviewFrame } from "@oxitone/protocol";
import { encodeFrame } from "./framing.js";
import { openSocket, PreviewConnection } from "./connection.js";
import { PreviewRunner, type RunnerOptions } from "./runner.js";
import { DawRunner } from "./daw-runner.js";
import { PreviewVst3Client } from "./vst3-client.js";
import { resolveSourceProject } from "../source/files/project-config.js";
import { assertSourceProjectCompatibility } from "../source/files/project-compatibility.js";
import { isOxi } from "../source/archive/format.js";
import { withSourceDirectory } from "../source/archive/session.js";

export interface PreviewOptions extends RunnerOptions {
  viewer?: string;
  headless?: boolean;
  edit?: boolean;
  documentSocket?: string;
}

export function parsePreviewArgs(args: string[]): { entry: string; options: PreviewOptions } {
  const entry = args.shift();
  if (!entry || entry.startsWith("--"))
    throw new Error(
      "Usage: oxitone preview <entry.ts|directory|song.oxi> [--no-watch] [--watch-path path] [--viewer path] [--headless]",
    );
  const options: PreviewOptions = { watch: true, watchPaths: [] };
  for (let index = 0; index < args.length; index++) {
    const arg = args[index];
    if (arg === "--watch") options.watch = true;
    else if (arg === "--no-watch") options.watch = false;
    else if (arg === "--headless") options.headless = true;
    else if (arg === "--viewer" || arg === "--watch-path" || arg === "--document-socket") {
      const value = args[++index];
      if (!value || value.startsWith("--")) throw new Error(`${arg} requires a path`);
      if (arg === "--document-socket") options.documentSocket = resolve(value);
      else if (arg === "--viewer") options.viewer = resolve(value);
      else options.watchPaths!.push(resolve(value));
    } else throw new Error(`Unknown preview option: ${arg}`);
  }
  return { entry: resolve(entry), options };
}

function viewerExecutable(path: string): string {
  if (!path.endsWith(".app")) return path;
  const bin = join(path, "Contents", "MacOS");
  const standalone = join(bin, "Oxitone");
  return existsSync(standalone) ? standalone : join(bin, "oxitone-preview");
}

export async function resolveViewerPath(explicit?: string, headless = false): Promise<string> {
  const configured = explicit ?? process.env.OXITONE_PREVIEW_PATH;
  if (configured !== undefined) {
    if (!configured.trim()) throw new Error("OXITONE_PREVIEW_PATH must not be empty");
    await access(viewerExecutable(configured), constants.X_OK);
    return configured;
  }
  const require = createRequire(import.meta.url);
  const candidates: string[] = [];
  try {
    const pkgDir = dirname(require.resolve(`@oxitone/preview-${process.platform}-${process.arch}/package.json`));
    candidates.push(join(pkgDir, "Oxitone Preview.app"), join(pkgDir, "bin", "oxitone-preview"));
  } catch {
    /* Local development or system-app fallback. */
  }
  for (const profile of ["release", "debug"]) {
    if (!headless)
      candidates.push(fileURLToPath(new URL(`../../../../target/${profile}/Oxitone Preview.app`, import.meta.url)));
    candidates.push(fileURLToPath(new URL(`../../../../target/${profile}/oxitone-preview`, import.meta.url)));
  }
  if (process.platform === "darwin" && !headless) {
    candidates.push("/Applications/Oxitone Preview.app", "/Applications/Oxitone.app");
  }
  for (const path of candidates) {
    try {
      await access(viewerExecutable(path), constants.X_OK);
      return path;
    } catch {
      /* Try next installed binary. */
    }
  }
  throw new Error(
    `Preview binary unavailable. Install @oxitone/preview-${process.platform}-${process.arch}, set OXITONE_PREVIEW_PATH, pass --viewer <path>, or run pnpm build:preview.`,
  );
}

export async function launchPreview(entry: string, options: PreviewOptions = {}): Promise<void> {
  if (!options.edit && isOxi(entry))
    return withSourceDirectory(entry, (root) => launchSourceViewer(root, { ...options, watch: false }, resolve(entry)));
  return launchSourceViewer(entry, options);
}

async function launchSourceViewer(entry: string, options: PreviewOptions, readOnlyArchive?: string): Promise<void> {
  const binary = await resolveViewerPath(options.viewer, options.headless);
  // Darwin's sockaddr_un is limited to 104 bytes; TMPDIR may already exceed it.
  const directory = await mkdtemp("/tmp/oxitone-preview-");
  await chmod(directory, 0o700);
  const path = join(directory, "ipc");
  const args = ["--socket", path, ...(options.headless ? ["--headless"] : [])];
  // Spawn the bundle's executable directly to retain the actual viewer PID.
  // `open -W` owns a separate process and cannot guarantee paired shutdown.
  const viewer = spawn(viewerExecutable(binary), args, {
    stdio: "inherit",
    // The read-only viewer has no DocumentView. Keep export destinations outside the expiring asset tree.
    env: {
      ...process.env,
      OXITONE_PREVIEW_ARCHIVE: readOnlyArchive,
      OXITONE_PREVIEW_ARCHIVE_ROOT: readOnlyArchive ? entry : undefined,
    },
  });
  let spawnError: Error | undefined;
  viewer.on("error", (error) => {
    spawnError = error;
  });
  let socket: Socket | undefined;
  let runner: PreviewRunner | undefined;
  let daw: DawRunner | undefined;
  let connection: PreviewConnection | undefined;
  let stop: (() => void) | undefined;
  let stopping = false;
  let failure: Error | undefined;
  let socketFailure: NodeJS.ErrnoException | undefined;
  const signal = () => {
    stopping = true;
    stop?.();
  };
  try {
    socket = await openSocket(path, viewer);
    if (spawnError) throw spawnError;
    connection = new PreviewConnection(
      socket,
      (revision) => {
        runner?.rejectRevision(revision);
        daw?.rejectRevision();
      },
      (requests) => daw?.receive(requests),
      options.edit,
    );
    const finished = new Promise<void>((done) => {
      stop = done;
      viewer.once("exit", (code, signal) => {
        if (!stopping && (code !== 0 || signal)) failure = new Error(`Preview viewer exited ${signal ?? code}`);
        done();
      });
      socket!.once("error", (error) => {
        socketFailure = error;
        done();
      });
      socket!.once("close", done);
    });
    process.once("SIGINT", signal);
    process.once("SIGTERM", signal);
    const send = (frame: PreviewFrame) => {
      if (frame.type === "diagnostic") console.error(`[${frame.code}] ${frame.message}`);
      connection!.send(frame);
    };
    if (options.edit) {
      daw = new DawRunner(entry, send, {
        ...options,
        documentSocket: options.documentSocket ?? join(directory, "document"),
        vst3Runtime: new PreviewVst3Client(path),
      });
      await daw.start();
    } else {
      const resolved = await resolveSourceProject(entry);
      assertSourceProjectCompatibility(resolved.projectRoot, resolved.config);
      const watchPaths = [...(options.watchPaths ?? []), ...(resolved.manifestPath ? [resolved.manifestPath] : [])];
      runner = new PreviewRunner(resolved.entry, send, { ...options, watchPaths, assetBaseDir: resolved.projectRoot });
      await runner.start();
    }
    const mode = options.edit ? "DAW" : "preview";
    console.error(`Oxitone ${mode} · ${options.watch === false ? "single build" : "watching"} ${entry}`);
    await finished;
  } finally {
    process.removeListener("SIGINT", signal);
    process.removeListener("SIGTERM", signal);
    connection?.close();
    await runner?.close();
    await daw?.close();
    if (socket?.writable && !socket.destroyed && !socket.writableEnded && !socket.readableEnded)
      socket.end(encodeFrame({ protocolVersion: "1.0", type: "shutdown" }));
    if (viewer.exitCode === null && viewer.signalCode === null) {
      await Promise.race([new Promise<void>((done) => viewer.once("exit", () => done())), delay(1500)]);
      if (viewer.exitCode === null && viewer.signalCode === null) viewer.kill("SIGKILL");
    }
    socket?.destroy();
    await rm(directory, { recursive: true, force: true });
  }
  if (failure) throw failure;
  // A clean viewer shutdown can race the final poll/write. Only these transport-close errors
  // are benign after the actual child exited successfully; parse errors and crashes still fail.
  if (socketFailure && !(viewer.exitCode === 0 && ["EPIPE", "ECONNRESET"].includes(socketFailure.code ?? "")))
    throw socketFailure;
}
