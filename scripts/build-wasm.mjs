import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const root = fileURLToPath(new URL("../", import.meta.url)).replace(/\/$/, "");
process.chdir(root);

const args = process.argv.slice(2);
let variant = "all";
let customFeatures;
let customOut;
for (let i = 0; i < args.length; i++) {
  const arg = args[i];
  if (arg === "--full") variant = "full";
  else if (arg === "--lite") variant = "lite";
  else if (arg === "--all") variant = "all";
  else if (arg === "--features") customFeatures = args[++i] ?? "";
  else if (arg === "--out") customOut = args[++i];
  else throw new Error(`Unknown build-wasm option: ${arg}`);
}

const rustc = execFileSync("rustup", ["which", "--toolchain", "stable", "rustc"], { encoding: "utf8" }).trim();
const cargoHome = (process.env.CARGO_HOME || join(homedir(), ".cargo")).replace(/\/$/, "");
const useSimd = process.env.OXITONE_WASM_SIMD !== "0";
const rustflags = [
  "-C",
  `target-feature=${useSimd ? "+" : "-"}simd128`,
  "-C",
  "link-arg=--max-memory=1073741824",
  "--remap-path-prefix",
  `${root}=/oxitone`,
  "--remap-path-prefix",
  `${cargoHome}=/cargo`,
];

const wasmOptMode = process.env.OXITONE_WASM_OPT;
const wasmOptBin = process.env.OXITONE_WASM_OPT_BIN || "wasm-opt";
let useWasmOpt = false;
if (wasmOptMode !== "0") {
  const probe = spawnSync(wasmOptBin, ["--version"], { stdio: "ignore" });
  if (probe.status === 0) useWasmOpt = true;
  else if (wasmOptMode === "1") throw new Error(`OXITONE_WASM_OPT=1 requires '${wasmOptBin}' (install binaryen)`);
}

function buildVariant({ label, cargoArgs, output }) {
  execFileSync(
    "rustup",
    [
      "run",
      "stable",
      "cargo",
      "build",
      "-p",
      "oxitone-wasm",
      "--profile",
      "wasm-release",
      "--target",
      "wasm32-unknown-unknown",
      ...cargoArgs,
      "--config",
      `target.wasm32-unknown-unknown.rustflags=${JSON.stringify(rustflags)}`,
    ],
    {
      stdio: "inherit",
      env: { ...process.env, RUSTC: rustc },
    },
  );
  const built = "target/wasm32-unknown-unknown/wasm-release/oxitone_wasm.wasm";
  mkdirSync(dirname(output), { recursive: true });
  if (useWasmOpt) {
    execFileSync(
      wasmOptBin,
      [
        "-Os",
        "--strip-debug",
        "--strip-producers",
        "--enable-bulk-memory",
        "--enable-multivalue",
        "--enable-mutable-globals",
        "--enable-nontrapping-float-to-int",
        "--enable-reference-types",
        "--enable-sign-ext",
        ...(useSimd ? ["--enable-simd"] : []),
        built,
        "-o",
        output,
      ],
      { stdio: "inherit" },
    );
  } else {
    copyFileSync(built, output);
  }
  const bytes = readFileSync(output);
  const gzipBytes = gzipSync(bytes, { level: 9 }).length;
  const suffix = useWasmOpt ? " (wasm-opt -Os)" : " (wasm-opt not found; install binaryen for further savings)";
  console.log(
    `${label} (${useSimd ? "SIMD128" : "scalar"}): ${(bytes.length / 1024).toFixed(1)} KiB raw, ${(gzipBytes / 1024).toFixed(1)} KiB gzip${suffix}`,
  );
}

if (customFeatures !== undefined) {
  const features = customFeatures.trim();
  const cargoArgs = features ? ["--no-default-features", "--features", features] : ["--no-default-features"];
  buildVariant({
    label: customOut ?? "packages/web/dist/oxitone-custom.wasm",
    cargoArgs,
    output: customOut ?? "packages/web/dist/oxitone-custom.wasm",
  });
} else {
  if (variant === "all" || variant === "full") {
    buildVariant({
      label: "oxitone.wasm (full)",
      cargoArgs: [],
      output: customOut && variant === "full" ? customOut : "packages/web/dist/oxitone.wasm",
    });
  }
  if (variant === "all" || variant === "lite") {
    buildVariant({
      label: "oxitone-lite.wasm (lite)",
      cargoArgs: ["--no-default-features", "--features", "lite"],
      output: customOut && variant === "lite" ? customOut : "packages/web/dist/oxitone-lite.wasm",
    });
  }
}
