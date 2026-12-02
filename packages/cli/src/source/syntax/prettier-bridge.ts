import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Worker } from "node:worker_threads";
import type { Options } from "prettier";

const SAB_BYTES = 16 * 1024 * 1024 + 16;
const HEADER_INTS = 4;
const TIMEOUT_MS = 10_000;
const STATUS_PENDING = 0;
const STATUS_OK = 1;
const STATUS_ERR = 2;

function resolvePrettierEsmUrl(requireFn: NodeJS.Require): string {
  try {
    const pkgPath = requireFn.resolve("prettier/package.json");
    const pkg = JSON.parse(readFileSync(pkgPath, "utf8")) as {
      main?: string;
      exports?: { "."?: string | { import?: string | { default?: string }; default?: string } };
    };
    const dot = pkg.exports?.["."];
    const target =
      typeof dot === "string"
        ? dot
        : typeof dot?.import === "string"
          ? dot.import
          : (dot?.import?.default ?? dot?.default ?? pkg.main);
    if (target) return pathToFileURL(resolve(dirname(pkgPath), target)).href;
  } catch {
    /* Fall back to standard module resolution. */
  }
  return pathToFileURL(requireFn.resolve("prettier")).href;
}

function resolveFallbackPrettierUrl(): string {
  try {
    return import.meta.resolve("prettier");
  } catch {
    return resolvePrettierEsmUrl(createRequire(import.meta.url));
  }
}

const fallbackPrettierUrl = resolveFallbackPrettierUrl();

// Keep the worker body free of static `import` statements so `{ eval: true }`
// executes uniformly in Node, Bun, and Deno (including `--deny-net`).
const WORKER_CODE = `
const cache = new Map();
let queue = Promise.resolve();
const ready = Promise.all([
  import("node:worker_threads"),
  import("node:fs"),
  import("node:module"),
  import("node:path"),
  import("node:url"),
]);

function resolveEsmEntry(req, readFileSync, dirname, resolve, pathToFileURL) {
  try {
    const pkgPath = req.resolve("prettier/package.json");
    const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
    const dot = pkg.exports?.["."];
    const target =
      typeof dot === "string"
        ? dot
        : typeof dot?.import === "string"
          ? dot.import
          : (dot?.import?.default ?? dot?.default ?? pkg.main);
    if (target) return pathToFileURL(resolve(dirname(pkgPath), target)).href;
  } catch {}
  return pathToFileURL(req.resolve("prettier")).href;
}

async function loadPrettier(fileName, fallbackUrl, readFileSync, createRequire, dirname, resolve, pathToFileURL) {
  let targetUrl = fallbackUrl;
  if (fileName) {
    try {
      const localEntry = resolve(dirname(resolve(fileName)), "__oxitone_prettier__.js");
      targetUrl = resolveEsmEntry(createRequire(localEntry), readFileSync, dirname, resolve, pathToFileURL);
    } catch {
      /* Project has no local prettier; use CLI's installation. */
    }
  }
  let instance = cache.get(targetUrl);
  if (!instance) {
    const mod = await import(targetUrl);
    instance = mod.default && typeof mod.default.format === "function" ? mod.default : mod;
    cache.set(targetUrl, instance);
  }
  return instance;
}

function sanitizeConfig(config) {
  if (!config || typeof config !== "object") return config ?? null;
  const out = {};
  for (const [key, value] of Object.entries(config)) {
    if (key === "plugins") {
      if (Array.isArray(value) && value.every((item) => typeof item === "string")) out[key] = value;
      continue;
    }
    if (value === null || ["string", "number", "boolean"].includes(typeof value)) out[key] = value;
  }
  return out;
}

ready.then(([{ workerData, parentPort }, { readFileSync }, { createRequire }, { dirname, resolve }, { pathToFileURL }]) => {
  const header = new Int32Array(workerData.sab, 0, ${HEADER_INTS});
  const payload = new Uint8Array(workerData.sab, ${HEADER_INTS * 4});
  const encoder = new TextEncoder();

  const finish = (status, text) => {
    const bytes = encoder.encode(text);
    if (bytes.length > payload.byteLength) {
      const overflow = encoder.encode("Prettier bridge response exceeds shared buffer");
      payload.set(overflow);
      header[1] = overflow.length;
      Atomics.store(header, 0, ${STATUS_ERR});
    } else {
      payload.set(bytes);
      header[1] = bytes.length;
      Atomics.store(header, 0, status);
    }
    Atomics.notify(header, 0, 1);
  };

  parentPort.on("message", (message) => {
    queue = queue.then(async () => {
      try {
        if (message.action === "clearCache") {
          for (const instance of cache.values()) {
            try { await instance.clearConfigCache?.(); } catch {}
          }
          cache.clear();
          finish(${STATUS_OK}, "null");
          return;
        }
        const prettier = await loadPrettier(
          message.fileName,
          workerData.fallbackPrettierUrl,
          readFileSync,
          createRequire,
          dirname,
          resolve,
          pathToFileURL,
        );
        if (message.action === "resolveConfig") {
          const config = await prettier.resolveConfig(message.fileName, { editorconfig: true });
          finish(${STATUS_OK}, JSON.stringify(sanitizeConfig(config)));
          return;
        }
        if (message.action === "format") {
          const config = message.fileName
            ? await prettier.resolveConfig(message.fileName, { editorconfig: true }).catch(() => null)
            : null;
          const formatted = await prettier.format(message.code, {
            ...(config ?? {}),
            ...(message.options ?? {}),
            parser: "typescript",
          });
          finish(${STATUS_OK}, JSON.stringify(formatted));
          return;
        }
        finish(${STATUS_ERR}, "Unknown prettier bridge action");
      } catch (error) {
        finish(${STATUS_ERR}, error instanceof Error ? error.message : String(error));
      }
    });
  });
}).catch((error) => {
  setTimeout(() => { throw error; }, 0);
});
`;

interface BridgeState {
  worker: Worker;
  sab: SharedArrayBuffer;
  header: Int32Array;
  payload: Uint8Array;
}

let state: BridgeState | undefined;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function failPendingWait(header: Int32Array, payload: Uint8Array, error: unknown): void {
  if (Atomics.load(header, 0) !== STATUS_PENDING) return;
  const text = error instanceof Error ? error.message : String(error);
  const bytes = encoder.encode(text);
  const slice = bytes.subarray(0, payload.byteLength);
  payload.set(slice);
  header[1] = slice.length;
  if (Atomics.compareExchange(header, 0, STATUS_PENDING, STATUS_ERR) === STATUS_PENDING) {
    Atomics.notify(header, 0, 1);
  }
}

function resetBridge(): void {
  const current = state;
  state = undefined;
  if (current) {
    void current.worker.terminate().catch(() => {});
  }
}

function ensureBridge(): BridgeState {
  if (state) return state;
  const sab = new SharedArrayBuffer(SAB_BYTES);
  const header = new Int32Array(sab, 0, HEADER_INTS);
  const payload = new Uint8Array(sab, HEADER_INTS * 4);
  const worker = new Worker(WORKER_CODE, {
    eval: true,
    workerData: { sab, fallbackPrettierUrl },
  });
  worker.unref();
  worker.on("error", (error) => {
    failPendingWait(header, payload, error);
    if (state?.worker === worker) state = undefined;
  });
  worker.on("exit", (code) => {
    failPendingWait(header, payload, `Prettier worker exited unexpectedly (${code})`);
    if (state?.worker === worker) state = undefined;
  });
  state = { worker, sab, header, payload };
  return state;
}

function callWorker<T>(message: Record<string, unknown>): T {
  const bridge = ensureBridge();
  Atomics.store(bridge.header, 0, STATUS_PENDING);
  bridge.worker.postMessage(message);
  const wait = Atomics.wait(bridge.header, 0, STATUS_PENDING, TIMEOUT_MS);
  if (wait === "timed-out") {
    resetBridge();
    throw new Error("Prettier worker timed out");
  }
  const status = Atomics.load(bridge.header, 0);
  const length = bridge.header[1]!;
  const text = decoder.decode(bridge.payload.slice(0, length));
  if (status !== STATUS_OK) {
    throw new Error(text || "Prettier worker failed");
  }
  return JSON.parse(text) as T;
}

/** Resolve Prettier + EditorConfig configuration synchronously across Node, Bun, and Deno. */
export function resolvePrettierConfigSync(fileName: string): Options | null {
  return callWorker<Options | null>({ action: "resolveConfig", fileName });
}

/** Format TypeScript code synchronously using resolved project Prettier configuration. */
export function formatWithPrettierSync(fileName: string, code: string, options: Options): string {
  return callWorker<string>({ action: "format", fileName, code, options });
}

/** Clear Prettier's internal config cache across cached project installations. */
export function clearPrettierCacheSync(): void {
  if (!state) return;
  try {
    callWorker<null>({ action: "clearCache" });
  } catch {
    resetBridge();
  }
}
