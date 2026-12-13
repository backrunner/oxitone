#!/usr/bin/env node
import { execFileSync, spawnSync } from "node:child_process";
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { verifyPreviewArchive } from "./verify-preview-archive.mjs";
import {
  bumpWorkspaceVersion,
  discoverPublishablePackages,
  REPO_ROOT,
  verifyWorkspaceVersion,
} from "./workspace-packages.mjs";

const MIN_OIDC_NPM = [11, 5, 1];
const DEFAULT_REGISTRY = "https://registry.npmjs.org";

function parseArgs(argv) {
  const [command = "help", ...rest] = argv;
  const opts = new Map();
  const flags = new Set();
  const positionals = [];
  for (let i = 0; i < rest.length; i++) {
    const token = rest[i];
    if (!token.startsWith("--")) {
      positionals.push(token);
      continue;
    }
    const eq = token.indexOf("=");
    if (eq !== -1) {
      opts.set(token.slice(2, eq), token.slice(eq + 1));
      continue;
    }
    const key = token.slice(2);
    const next = rest[i + 1];
    if (next !== undefined && !next.startsWith("--")) {
      opts.set(key, next);
      i++;
    } else {
      flags.add(key);
    }
  }
  return { command, opts, flags, positionals };
}

function selectPackages(opts, flags) {
  let packages = discoverPublishablePackages();
  if (flags.has("platform-only")) packages = packages.filter((pkg) => pkg.platform);
  if (flags.has("js-only")) packages = packages.filter((pkg) => !pkg.platform);
  const arch = opts.get("arch");
  if (arch) packages = packages.filter((pkg) => pkg.arch === arch);
  const filter = opts.get("filter");
  if (filter) {
    const wanted = new Set(
      filter
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
    );
    packages = packages.filter((pkg) => wanted.has(pkg.name) || wanted.has(pkg.dirName));
  }
  if (packages.length === 0) throw new Error("No publishable packages matched the selection");
  return packages;
}

function assertMinNpmVersion() {
  const version = execFileSync("npm", ["--version"], { encoding: "utf8" }).trim();
  const parts = version.split(/[.+-]/).slice(0, 3).map(Number);
  const ok =
    parts[0] > MIN_OIDC_NPM[0] ||
    (parts[0] === MIN_OIDC_NPM[0] &&
      (parts[1] > MIN_OIDC_NPM[1] || (parts[1] === MIN_OIDC_NPM[1] && parts[2] >= MIN_OIDC_NPM[2])));
  if (!ok) throw new Error(`npm Trusted Publishing requires npm >= 11.5.1, found ${version}`);
}

function isAlreadyPublished(name, version, registry, env) {
  const res = spawnSync("npm", ["view", `${name}@${version}`, "version", "--registry", registry], {
    env,
    encoding: "utf8",
    stdio: "pipe",
  });
  return res.status === 0 && (res.stdout ?? "").trim() === version;
}

function tarballFilename(name, version) {
  return `${name.replace(/^@/, "").replaceAll("/", "-")}-${version}.tgz`;
}

function packSelection(packages, outDir) {
  mkdirSync(outDir, { recursive: true });
  const entries = [];
  for (const pkg of packages) {
    const filename = tarballFilename(pkg.name, pkg.version);
    const outPath = join(outDir, filename);
    execFileSync("pnpm", ["-C", pkg.path, "pack", "--out", outPath], {
      cwd: REPO_ROOT,
      stdio: "inherit",
    });
    if (!existsSync(outPath)) throw new Error(`Expected packed tarball at ${outPath}`);
    if (pkg.name.startsWith("@oxitone/preview-darwin-")) verifyPreviewArchive(outPath);
    entries.push({ name: pkg.name, version: pkg.version, filename, platform: pkg.platform });
    console.log(`Packed ${pkg.name}@${pkg.version} -> ${filename}`);
  }
  writeFileSync(join(outDir, "manifest.json"), `${JSON.stringify({ packages: entries }, null, 2)}\n`);
  return entries;
}

function collectTarballs(dir) {
  const byName = new Map();
  const walk = (current) => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.name === "manifest.json") {
        const manifest = JSON.parse(readFileSync(full, "utf8"));
        for (const item of manifest.packages ?? []) {
          const tarball = join(current, item.filename);
          if (existsSync(tarball)) byName.set(item.name, { ...item, tarball });
        }
      }
    }
  };
  walk(dir);
  return byName;
}

async function verifyOidc(packages) {
  const reqUrl = process.env.ACTIONS_ID_TOKEN_REQUEST_URL;
  const reqToken = process.env.ACTIONS_ID_TOKEN_REQUEST_TOKEN;
  if (!reqUrl || !reqToken) throw new Error("verify-oidc must run in GitHub Actions with id-token: write");
  const url = new URL(reqUrl);
  url.searchParams.set("audience", "npm:registry.npmjs.org");
  const identity = await fetch(url, { headers: { Authorization: `Bearer ${reqToken}` } });
  if (!identity.ok) throw new Error(`GitHub OIDC token request failed: HTTP ${identity.status}`);
  const { value } = await identity.json();
  for (const pkg of packages) {
    const res = await fetch(
      `https://registry.npmjs.org/-/npm/v1/oidc/token/exchange/package/${encodeURIComponent(pkg.name)}`,
      { method: "POST", headers: { Authorization: `Bearer ${value}` } },
    );
    await res.body?.cancel();
    if (res.status !== 201) throw new Error(`${pkg.name}: npm OIDC exchange failed (HTTP ${res.status})`);
    console.log(`${pkg.name}: npm Trusted Publishing accepted`);
  }
}

function publishSelection(packages, opts, flags) {
  const dryRun = flags.has("dry-run");
  const skipExisting = !flags.has("no-skip-existing");
  const hasExplicitToken = Boolean(process.env.NPM_TOKEN || process.env.NODE_AUTH_TOKEN);
  const trustedPublisher =
    !hasExplicitToken &&
    !flags.has("no-trusted-publisher") &&
    (flags.has("trusted-publisher") || process.env.GITHUB_ACTIONS === "true");
  const provenance = !flags.has("no-provenance") && (flags.has("provenance") || process.env.GITHUB_ACTIONS === "true");
  const registry = opts.get("registry") ?? DEFAULT_REGISTRY;
  const tag = opts.get("tag") ?? "latest";
  const fromDir = opts.get("from-dir");

  if (trustedPublisher && !dryRun) assertMinNpmVersion();

  const env = { ...process.env };
  if (trustedPublisher) {
    // Clear static token variables so npm CLI uses OIDC Trusted Publishing.
    delete env.NODE_AUTH_TOKEN;
    delete env.NPM_TOKEN;
    delete env.npm_config__authToken;
  } else if (hasExplicitToken && !env.NODE_AUTH_TOKEN && env.NPM_TOKEN) {
    env.NODE_AUTH_TOKEN = env.NPM_TOKEN;
    env.npm_config__authToken = env.NPM_TOKEN;
  }

  let prepacked;
  let tempDir;
  if (fromDir) {
    prepacked = collectTarballs(resolve(fromDir));
  } else {
    tempDir = mkdtempSync(join(tmpdir(), "oxitone-npm-pack-"));
    packSelection(packages, tempDir);
    prepacked = collectTarballs(tempDir);
  }

  const results = [];
  try {
    for (const pkg of packages) {
      const entry = prepacked.get(pkg.name);
      if (!entry) throw new Error(`Missing packed tarball for ${pkg.name}@${pkg.version}`);
      if (entry.version !== pkg.version) {
        throw new Error(`Tarball version mismatch for ${pkg.name}: expected ${pkg.version}, got ${entry.version}`);
      }
      if (skipExisting && isAlreadyPublished(pkg.name, pkg.version, registry, env)) {
        console.log(`SKIP ${pkg.name}@${pkg.version} (already published)`);
        results.push({ name: pkg.name, version: pkg.version, status: "skipped" });
        continue;
      }
      const args = ["publish", entry.tarball, "--registry", registry, "--tag", tag, "--access", "public"];
      if (provenance && (!dryRun || process.env.GITHUB_ACTIONS === "true")) args.push("--provenance");
      if (dryRun) args.push("--dry-run");
      execFileSync("npm", args, { cwd: REPO_ROOT, env, stdio: "inherit" });
      results.push({ name: pkg.name, version: pkg.version, status: dryRun ? "dry-run" : "published" });
    }
  } finally {
    if (tempDir) rmSync(tempDir, { recursive: true, force: true });
  }

  const summaryPath = process.env.GITHUB_STEP_SUMMARY;
  if (summaryPath) {
    const lines = [
      `## npm ${dryRun ? "Dry-Run" : "Publish"} Summary`,
      "",
      `- Registry: \`${registry}\``,
      `- Dist-tag: \`${tag}\``,
      `- Trusted Publishing (OIDC): ${trustedPublisher ? "enabled" : "disabled"}`,
      "",
      "| Package | Version | Status |",
      "| --- | --- | --- |",
      ...results.map((r) => `| \`${r.name}\` | \`${r.version}\` | ${r.status} |`),
      "",
    ];
    appendFileSync(summaryPath, lines.join("\n"));
  }
}

async function main() {
  const { command, opts, flags, positionals } = parseArgs(process.argv.slice(2));
  if (command === "list") {
    const packages = selectPackages(opts, flags);
    if (flags.has("json")) {
      console.log(
        JSON.stringify(
          packages.map(({ name, version, relativePath, platform, arch }) => ({
            name,
            version,
            relativePath,
            platform,
            arch,
          })),
          null,
          2,
        ),
      );
      return;
    }
    for (const pkg of packages) {
      console.log(`${pkg.name}\t${pkg.version}\t${pkg.platform ? `platform:${pkg.arch}` : "js"}\t${pkg.relativePath}`);
    }
    return;
  }
  if (command === "verify-version") {
    const version = positionals[0] ?? opts.get("version");
    if (!version) throw new Error("Usage: npm-packages.mjs verify-version <semver>");
    verifyWorkspaceVersion(version);
    console.log(`Verified workspace version ${version}`);
    return;
  }
  if (command === "bump") {
    const version = positionals[0] ?? opts.get("version");
    if (!version) throw new Error("Usage: npm-packages.mjs bump <semver>");
    bumpWorkspaceVersion(version);
    console.log(`Bumped workspace version to ${version}`);
    return;
  }
  if (command === "pack") {
    const packages = selectPackages(opts, flags);
    const outDir = resolve(opts.get("out") ?? join(REPO_ROOT, "target", "npm-tarballs"));
    packSelection(packages, outDir);
    return;
  }
  if (command === "verify-oidc") {
    await verifyOidc(selectPackages(opts, flags));
    return;
  }
  if (command === "publish") {
    publishSelection(selectPackages(opts, flags), opts, flags);
    return;
  }
  console.log(
    "Usage: node scripts/release/npm-packages.mjs <list|verify-version|bump|pack|verify-oidc|publish> [options]",
  );
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
});
