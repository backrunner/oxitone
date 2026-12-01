import type { ChildProcess, SpawnOptions } from "node:child_process";
import { writeFileSync } from "node:fs";
import { runtime } from "./runtime.js";

/** Keep project stdout and stderr independent of the single JSON result. */
export function workerStdio(stdout: "pipe" | "ignore"): Pick<SpawnOptions, "stdio" | "serialization"> {
  // Bun 1.3 can close reused descriptors when collecting an extra child_process pipe.
  return runtime === "bun"
    ? { stdio: ["ignore", stdout, "pipe", "ipc"], serialization: "advanced" }
    : { stdio: ["ignore", stdout, "pipe", "pipe"] };
}

export function readWorkerResult(child: ChildProcess, consume: (chunk: Buffer) => void): void {
  if (runtime === "bun") {
    child.on("message", (message) => {
      if (typeof message !== "string") return;
      consume(Buffer.from(message));
      if (child.connected && !child.killed) child.send("received", () => {});
    });
  } else child.stdio[3]?.on("data", consume);
}

export function writeWorkerResult(result: string): void {
  if (runtime === "bun") {
    if (!process.send) throw new Error("Worker result channel is unavailable");
    // Keep the child alive until a large message is completely drained by the parent.
    process.once("message", () => process.disconnect?.());
    process.send(result);
  } else writeFileSync(3, result);
}
