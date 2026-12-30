/** Private Document Service entry for Oxitone.app. GPUI owns the window and the listening socket. */
import { constants } from "node:fs";
import { copyFile, writeFile } from "node:fs/promises";
import { stop as stopBundler } from "esbuild";
import { isOxi } from "../source/archive/format.js";
import { dirname, join } from "node:path";
import { createProject } from "../project-cmd/init.js";
import { defaults } from "../project-cmd/starter.js";
import { openSocket, PreviewConnection } from "./connection.js";
import { DawRunner } from "./daw-runner.js";
import { PreviewVst3Client } from "./vst3-client.js";

async function attach(socketPath: string, action: string, project: string) {
  const socket = await openSocket(socketPath);
  let error: Error | undefined;
  const stopped = new Promise<void>((done) => {
    socket.once("error", (cause) => {
      error = cause;
    });
    socket.once("close", () => done());
    // The app owns the write end. EOF covers closing the window and process termination.
    process.stdin.once("end", () => done());
    process.stdin.resume();
  });
  const opening = new AbortController();
  void stopped.then(() => opening.abort());
  const runner = new DawRunner(project, (frame) => connection.send(frame), {
    vst3Runtime: new PreviewVst3Client(socketPath),
    documentSocket: join(dirname(socketPath), "document"),
  });
  const connection = new PreviewConnection(
    socket,
    () => runner.rejectRevision(),
    (requests) => runner.receive(requests),
    true,
  );
  try {
    if (action === "create") await createProject(project);
    else if (action === "create-empty") await createProject(project, { ...defaults, template: "empty" });
    else if (action === "demo") {
      if (!isOxi(project)) throw new Error("Choose an .oxi file for the demo copy");
      const demo = new URL("../../../Glass Harbor.oxi", import.meta.url);
      await copyFile(demo, project, constants.COPYFILE_EXCL);
    } else if (action !== "open") throw new Error("Expected open, create, create-empty or demo");
    try {
      await runner.start(opening.signal);
    } catch (cause) {
      if (!opening.signal.aborted || cause !== opening.signal.reason) throw cause;
    }
    await stopped;
    if (error && !["EPIPE", "ECONNRESET"].includes((error as NodeJS.ErrnoException).code ?? "")) throw error;
  } finally {
    process.stdin.pause();
    connection.close();
    socket.destroy();
    // The desktop service owns a private esbuild process. An in-flight resolver may
    // still be blocked on a filesystem after the author has closed this window.
    await stopBundler();
    await runner.close();
  }
}

const [socket, action, project] = process.argv.slice(2);
if (!socket || !project || !action) throw new Error("This service must be launched by Oxitone.app");
attach(socket, action, project).catch(async (cause: unknown) => {
  const message = cause instanceof Error ? cause.message : String(cause);
  console.error(message);
  await writeFile(join(dirname(socket), "error"), message.slice(0, 4096), { mode: 0o600 }).catch(() => {});
  process.exitCode = 1;
});
