import { spawn, type ChildProcess } from "node:child_process";
import { access, chmod, mkdtemp, rm } from "node:fs/promises";
import { constants } from "node:fs";
import { createRequire } from "node:module";
import { connect, type Socket } from "node:net";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import {
  ErrorCode,
  OxitoneError,
  PROTOCOL_MAJOR,
  PROTOCOL_MINOR,
  PROTOCOL_VERSION,
  type PreviewFrame,
  type PreviewResponse,
} from "@oxitone/protocol";
import { FrameDecoder, encodeFrame } from "./framing.js";
import { parsePreviewResponse } from "./response.js";
import { PreviewRunner, type RunnerOptions } from "./runner.js";
import { DawRunner } from "./daw-runner.js";
import { PreviewVst3Client } from "./vst3-client.js";
import { resolveSourceProject } from "../source/files/project-config.js";
import { assertSourceProjectCompatibility } from "../source/files/project-compatibility.js";

export interface PreviewOptions extends RunnerOptions {
  viewer?: string;
  headless?: boolean;
  edit?: boolean;
  documentSocket?: string;
}

export function parsePreviewArgs(args: string[]): { entry: string; options: PreviewOptions } {
  const entry = args.shift();
  if (!entry || entry.startsWith("--"))
    throw new Error("Usage: oxitone preview <entry.ts> [--no-watch] [--watch-path path] [--viewer path] [--headless]");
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
  return path.endsWith(".app") ? join(path, "Contents", "MacOS", "oxitone-preview") : path;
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
    candidates.push("/Applications/Oxitone Preview.app");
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

async function openSocket(path: string, child: ChildProcess): Promise<Socket> {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (child.exitCode !== null || child.signalCode !== null)
      throw new Error("Preview viewer exited before connecting");
    try {
      return await new Promise<Socket>((accept, reject) => {
        const socket = connect(path);
        socket.once("error", (error) => {
          socket.destroy();
          reject(error);
        });
        socket.once("connect", () => {
          socket.removeAllListeners("error");
          accept(socket);
        });
      });
    } catch (error) {
      if (!["ENOENT", "ECONNREFUSED"].includes((error as NodeJS.ErrnoException).code ?? "")) throw error;
      await delay(50);
    }
  }
  throw new Error("Preview viewer connection timed out");
}

export function verifyPreviewStateCompatibility(
  response: Extract<PreviewResponse, { type: "state" }>,
  requireDocumentProtocol = false,
): void {
  if (requireDocumentProtocol && response.documentProtocolVersion !== "2.0") {
    throw new Error("DAW requires a viewer supporting document protocol 2.0; rebuild oxitone-preview");
  }
  if (response.engineProtocolVersion !== undefined) {
    const match = /^(\d+)\.(\d+)$/.exec(response.engineProtocolVersion);
    const major = match ? Number(match[1]) : Number.NaN;
    const minor = match ? Number(match[2]) : Number.NaN;
    if (!match || major !== PROTOCOL_MAJOR || minor < PROTOCOL_MINOR) {
      throw new OxitoneError(
        ErrorCode.ProtocolVersionUnsupported,
        `Preview viewer speaks engine protocol ${response.engineProtocolVersion} (viewer ${response.engineVersion ?? "unknown"}), but CLI requires ${PROTOCOL_VERSION}; upgrade Oxitone or rebuild Oxitone Preview.app`,
        {
          details: {
            viewerEngineProtocol: response.engineProtocolVersion,
            ...(response.engineVersion ? { viewerVersion: response.engineVersion } : {}),
            requiredProtocol: PROTOCOL_VERSION,
            action: "upgrade-oxitone",
          },
        },
      );
    }
  }
}

/** One frame in flight; latest queued snapshots replace superseded work. */
export class PreviewConnection {
  private queue: PreviewFrame[] = [];
  private busy = false;
  private closed = false;
  private decoder = new FrameDecoder();
  private inFlight: PreviewFrame | undefined;
  constructor(
    private readonly socket: Socket,
    private readonly rejected: (revision: string) => void = () => {},
    private readonly documentRequests: (requests: readonly unknown[]) => void = () => {},
    private readonly requireDocumentProtocol = false,
  ) {
    socket.on("end", () => this.close());
    socket.on("close", () => this.close());
    socket.on("data", (chunk: Buffer) => {
      try {
        for (const value of this.decoder.push(chunk)) {
          const { response, documentRequests } = parsePreviewResponse(value);
          if (response.type === "state") {
            verifyPreviewStateCompatibility(response, this.requireDocumentProtocol);
          }
          if (documentRequests.length) this.documentRequests(documentRequests);
          if (response.type === "rejected") {
            console.error(`[${response.code}] ${response.message}`);
            if (this.inFlight?.type === "snapshot") this.rejected(this.inFlight.snapshot.revision);
          }
          this.inFlight = undefined;
          this.busy = false;
          this.flush();
        }
      } catch (error) {
        socket.destroy(error as Error);
      }
    });
  }
  send(frame: PreviewFrame): void {
    if (this.closed) return;
    // Status, diagnostics and snapshots are replaceable presentation messages.
    if (["snapshot", "status", "diagnostic", "query"].includes(frame.type))
      this.queue = this.queue.filter((queued) => queued.type !== frame.type);
    if (frame.type === "document" && frame.message.type === "event") {
      this.queue = this.queue.filter((queued) => queued.type !== "document" || queued.message.type !== "event");
    }
    if (this.queue.length >= 64) {
      this.socket.destroy(new Error("preview command queue exceeded 64 frames"));
      return;
    }
    this.queue.push(frame);
    this.flush();
  }
  private flush(): void {
    if (
      this.closed ||
      this.busy ||
      this.socket.destroyed ||
      !this.socket.writable ||
      this.socket.writableEnded ||
      this.socket.readableEnded
    )
      return;
    const frame = this.queue.shift();
    if (frame) {
      this.busy = true;
      this.inFlight = frame;
      this.socket.write(encodeFrame(frame));
    }
  }
  close(): void {
    this.closed = true;
    this.queue = [];
  }
}

export async function launchPreview(entry: string, options: PreviewOptions = {}): Promise<void> {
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
