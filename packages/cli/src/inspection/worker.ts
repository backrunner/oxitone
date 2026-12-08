import { inspectBundle } from "./entry.js";
import { writeEvaluationFailure } from "../source/eval/evaluation-failure.js";
import { writeWorkerResult } from "../worker-result.js";

try {
  const { input, options } = JSON.parse(process.argv[3]!);
  const report = await inspectBundle(process.argv[2]!, input, options);
  writeWorkerResult(JSON.stringify(report));
} catch (error) {
  writeEvaluationFailure(error);
  process.exitCode = 1;
}
