import type { ChildProcess } from "node:child_process";
import { connect, type Socket } from "node:net";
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

export async function openSocket(path: string, child?: ChildProcess): Promise<Socket> {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (child && (child.exitCode !== null || child.signalCode !== null))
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
