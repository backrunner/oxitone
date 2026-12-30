import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync } from "node:fs";
import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { createServer, type Socket } from "node:net";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { until } from "../helpers/preview-helpers.js";

const desktop = fileURLToPath(new URL("../../dist/preview/desktop.js", import.meta.url));

it.runIf(process.platform !== "win32")("releases a new archive and a stuck bundler on desktop EOF", async () => {
  // Keep the Unix socket path under the macOS limit, even for a long checkout name.
  const root = await mkdtemp("/tmp/oxitone-start-");
  const socket = join(root, "ipc");
  const project = join(root, "Session.oxi");
  const resolver = join(root, "waiting.cjs");
  const busy = join(root, "started");
  const stopped = join(root, "stopped");
  let client: Socket | undefined;
  const server = createServer((peer) => {
    client = peer;
    peer.resume();
  });
  try {
    await writeFile(
      resolver,
      `#!/usr/bin/env node
const { writeFileSync } = require("node:fs");
process.on("SIGTERM", () => {
  writeFileSync(${JSON.stringify(stopped)}, "closed");
  process.exit(0);
});
writeFileSync(${JSON.stringify(busy)}, "resolving");
setTimeout(() => process.exit(1), 20000);
`,
      { mode: 0o700 },
    );
    server.listen(socket);
    await once(server, "listening");
    const service = spawn(process.execPath, [desktop, socket, "create", project], {
      cwd: root,
      env: { ...process.env, TMPDIR: root, ESBUILD_BINARY_PATH: resolver, OXITONE_PREVIEW_SIMULATED: "1" },
    });
    let log = "";
    service.stderr.setEncoding("utf8").on("data", (chunk) => (log += chunk));
    try {
      await until(() => existsSync(busy) || service.exitCode !== null, 15_000);
      expect(existsSync(busy), log).toBe(true);
      const original = await readFile(project);
      const copies = async () => (await readdir(root)).filter((name) => name.startsWith("oxitone-oxi-"));
      expect(await copies()).toHaveLength(1);
      service.stdin.end();
      await until(() => service.exitCode !== null && existsSync(stopped), 5_000);
      expect(service.exitCode, log).toBe(0);
      expect(await copies()).toEqual([]);
      expect(await readFile(project)).toEqual(original);
      expect(existsSync(join(root, "error"))).toBe(false);
    } finally {
      if (service.exitCode === null) service.kill();
    }
  } finally {
    client?.destroy();
    server.close();
    await rm(root, { force: true, recursive: true });
  }
});
