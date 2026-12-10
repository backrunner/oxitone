import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

/**
 * Resolve optional Apple Developer ID signing / notarization settings from env.
 * When absent, macOS binaries use ad-hoc signing (`codesign --sign -`), which is
 * sufficient for npm optional packages and Homebrew Formula installs.
 */
export function resolveSigningConfig(env = process.env) {
  const identity = (env.OXITONE_CODESIGN_IDENTITY || env.APPLE_SIGNING_IDENTITY || "").trim();
  const keychain = (env.OXITONE_SIGNING_KEYCHAIN || "").trim() || undefined;
  const notaryProfile = (env.OXITONE_NOTARY_PROFILE || "").trim() || undefined;
  const notaryKeyPath = (env.OXITONE_NOTARY_KEY_PATH || "").trim() || undefined;
  const notaryKeyId =
    (env.OXITONE_NOTARY_KEY_ID || env.APPLE_API_KEY_ID || env.APP_STORE_CONNECT_API_KEY_ID || "").trim() || undefined;
  const notaryIssuer =
    (env.OXITONE_NOTARY_ISSUER_ID || env.APPLE_API_ISSUER || env.APP_STORE_CONNECT_API_ISSUER_ID || "").trim() ||
    undefined;

  const hasDeveloperId = identity.length > 0 && identity !== "-";
  const hasNotary = Boolean(notaryProfile || (notaryKeyPath && notaryKeyId && notaryIssuer));

  return {
    mode: hasDeveloperId ? "developer-id" : "ad-hoc",
    identity: hasDeveloperId ? identity : "-",
    keychain,
    hasNotary: hasDeveloperId && hasNotary,
    notaryProfile,
    notaryKeyPath,
    notaryKeyId,
    notaryIssuer,
  };
}

/** Sign a Mach-O binary or `.app` bundle (Developer ID when configured, ad-hoc otherwise). */
export function signMacPath(targetPath, options = {}) {
  if (process.platform !== "darwin") return { mode: "skipped", notarized: false };
  const resolved = resolve(targetPath);
  const config = options.config ?? resolveSigningConfig();
  const isBundle = resolved.endsWith(".app") && statSync(resolved).isDirectory();

  const args = ["--force"];
  if (isBundle) args.push("--deep");
  if (config.mode === "developer-id") {
    args.push("--options", "runtime", "--timestamp");
    if (config.keychain) args.push("--keychain", config.keychain);
  }
  args.push("--sign", config.identity, resolved);
  execFileSync("codesign", args, { stdio: "inherit" });

  const verifyArgs = ["--verify", "--strict"];
  if (isBundle) verifyArgs.push("--deep");
  verifyArgs.push(resolved);
  execFileSync("codesign", verifyArgs, { stdio: "inherit" });

  let notarized = false;
  if (options.notarize && isBundle && config.hasNotary) {
    notarizeAppBundle(resolved, config);
    notarized = true;
  }
  return { mode: config.mode, notarized };
}

function notarizeAppBundle(appPath, config) {
  const workDir = mkdtempSync(join(tmpdir(), "oxitone-notary-"));
  try {
    const zipPath = join(workDir, `${basename(appPath)}.zip`);
    execFileSync("ditto", ["-c", "-k", "--keepParent", appPath, zipPath], { stdio: "inherit" });
    const authArgs = config.notaryProfile
      ? ["--keychain-profile", config.notaryProfile, ...(config.keychain ? ["--keychain", config.keychain] : [])]
      : ["--key", config.notaryKeyPath, "--key-id", config.notaryKeyId, "--issuer", config.notaryIssuer];
    execFileSync("xcrun", ["notarytool", "submit", zipPath, ...authArgs, "--wait"], { stdio: "inherit" });
    execFileSync("xcrun", ["stapler", "staple", appPath], { stdio: "inherit" });
    execFileSync("xcrun", ["stapler", "validate", appPath], { stdio: "inherit" });
  } finally {
    rmSync(workDir, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const notarize = process.argv.includes("--notarize");
  const targets = process.argv.slice(2).filter((arg) => !arg.startsWith("--"));
  if (targets.length === 0) {
    console.error("Usage: node scripts/release/sign-macos.mjs [--notarize] <path> [...]");
    process.exit(2);
  }
  for (const target of targets) {
    const result = signMacPath(target, { notarize });
    console.log(`Signed ${target} (${result.mode}${result.notarized ? ", notarized" : ""})`);
  }
}
