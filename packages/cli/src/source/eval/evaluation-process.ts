import { spawn } from "node:child_process";
import { workerArguments } from "../../runtime.js";
import { readWorkerResult, workerStdio } from "../../worker-result.js";
import { ErrorCode, OxitoneError } from "@oxitone/protocol";
import { readEvaluationFailure } from "./evaluation-failure.js";
import { sourceSpan } from "./source-timing.js";

const MAX_RESULT = 64 * 1024 * 1024;

/** The child is disposable, bounded, and never part of an audio callback. It is not a JS security sandbox. */
export async function runEvaluationProcess(
  bundle: string,
  key: string,
  cwd: string,
  signal: AbortSignal,
  timeoutMs: number,
  workerName: "project-worker" | "plugin-worker",
): Promise<unknown> {
  signal.throwIfAborted();
  const worker = new URL(`./${workerName}.js`, import.meta.url);
  const done = sourceSpan("worker");
  return new Promise((accept, reject) => {
    const child = spawn(process.execPath, workerArguments(worker, bundle, key, cwd), {
      cwd,
      ...workerStdio("ignore"),
    });
    const chunks: Buffer[] = [];
    let bytes = 0;
    let diagnostics = "";
    let failure: Error | undefined;
    const stop = (error: Error) => {
      failure ??= error;
      child.kill("SIGKILL");
    };
    const abort = () => stop(new OxitoneError(ErrorCode.SourceChanged, "source evaluation cancelled"));
    signal.addEventListener("abort", abort, { once: true });
    if (signal.aborted) abort();
    const timer = setTimeout(
      () => stop(new OxitoneError(ErrorCode.BudgetExceeded, "source execution timed out")),
      timeoutMs,
    );
    child.stderr?.on("data", (chunk: Buffer) => {
      diagnostics = (diagnostics + chunk.toString()).slice(-16_384);
    });
    readWorkerResult(child, (chunk) => {
      bytes += chunk.length;
      if (bytes > MAX_RESULT)
        stop(new OxitoneError(ErrorCode.BudgetExceeded, "source evaluation result exceeds 64 MiB"));
      else chunks.push(chunk);
    });
    child.on("error", (error) => {
      failure ??= error;
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      signal.removeEventListener("abort", abort);
      if (failure) {
        reject(failure);
        return;
      }
      if (code !== 0) {
        reject(
          readEvaluationFailure(Buffer.concat(chunks)) ??
            new OxitoneError(ErrorCode.DraftInvalid, diagnostics || `source execution exited ${code}`),
        );
        return;
      }
      try {
        accept(JSON.parse(Buffer.concat(chunks).toString("utf8")));
      } catch (error) {
        reject(error);
      }
    });
  }).finally(done);
}
