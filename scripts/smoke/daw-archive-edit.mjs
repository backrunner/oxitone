import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { connect } from "node:net";
import { encodeFrame, FrameDecoder } from "../../packages/cli/dist/preview/framing.js";

// The bridge belongs to this disposable child. Verify the same versioned request path
// that the GUI uses and inspect the persisted result after the actual AppKit close.
export function editArchive(socketPath, fresh, alternate) {
  const decoder = new FrameDecoder();
  const client = connect(socketPath);
  let stage = 0;
  let temporary;
  const operations = [
    { kind: "project", edit: { kind: "tempo", bpm: 127 } },
    { kind: "saveCopy", path: alternate },
    { kind: "project", edit: { kind: "tempo", bpm: 131 } },
    { kind: "save" },
  ];
  let latest;
  const done = new Promise((resolve, reject) => {
    client.on("error", reject);
    client.on("close", () => {
      if (stage !== operations.length + 1) reject(new Error("Document bridge closed before save"));
    });
    client.on("data", (chunk) => {
      try {
        for (const message of decoder.push(chunk)) {
          if (message.type === "response") {
            assert(message.accepted, JSON.stringify(message.error));
            assert.equal(message.requestId, "stream/daw-smoke/" + stage);
            if (stage === operations.length) {
              assert(!latest.modified && latest.savedRevision === 2);
              stage++;
              client.end();
              resolve(temporary);
              return;
            }
            if (stage === 2) {
              assert(latest.modified && latest.savedRevision === 0);
              assert(existsSync(alternate));
            }
          } else {
            latest = message.view;
            assert.equal(latest.archivePath, fresh);
            temporary = latest.projectRoot;
            if (stage !== 0 || latest.status !== "ready") continue;
          }
          const operation = operations[stage];
          const requestId = "stream/daw-smoke/" + ++stage;
          client.write(
            encodeFrame({
              documentProtocolVersion: "2.0",
              sessionId: latest.sessionId,
              requestId,
              baseRevision: latest.revision,
              operation,
            }),
          );
        }
      } catch (error) {
        reject(error);
        client.destroy();
      }
    });
  });
  return done;
}
