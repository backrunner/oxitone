import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const cliEntry = fileURLToPath(new URL("../../dist/index.js", import.meta.url));
const cliPkg = JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8")) as { version: string };
const formulaScript = fileURLToPath(
  new URL("../../../../scripts/release/update-homebrew-formula.mjs", import.meta.url),
);

describe("CLI packaging contracts", () => {
  it("reports its package version with --version and -v", () => {
    for (const flag of ["--version", "-v"]) {
      const stdout = execFileSync(process.execPath, [cliEntry, flag], { encoding: "utf8" }).trim();
      expect(stdout).toBe(`oxitone ${cliPkg.version}`);
    }
  });

  it("renders a valid Homebrew formula with both macOS architectures and explicit binary env paths", () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-formula-test-"));
    try {
      const output = join(dir, "Formula", "oxitone.rb");
      execFileSync(
        process.execPath,
        [
          formulaScript,
          "--version",
          "0.2.0",
          "--tag",
          "v0.2.0",
          "--repo",
          "backrunner/oxitone",
          "--arm64-sha",
          "a".repeat(64),
          "--x64-sha",
          "b".repeat(64),
          "--output",
          output,
        ],
        { encoding: "utf8" },
      );
      const formula = readFileSync(output, "utf8");
      expect(formula).toContain("class Oxitone < Formula");
      expect(formula).toContain('depends_on "node@24"');
      expect(formula).toContain("oxitone-v0.2.0-darwin-arm64.tar.gz");
      expect(formula).toContain("oxitone-v0.2.0-darwin-x64.tar.gz");
      expect(formula).toContain(`sha256 "${"a".repeat(64)}"`);
      expect(formula).toContain(`sha256 "${"b".repeat(64)}"`);
      expect(formula).toContain("OXITONE_NATIVE_PATH");
      expect(formula).toContain("OXITONE_VST3_HOST_PATH");
      expect(formula).toContain("OXITONE_PREVIEW_PATH");
      expect(formula).toContain('OXITONE_INSTALL_CHANNEL="homebrew"');
      expect(formula).toContain("install-receipt.json");
      expect(formula).toContain("#{libexec}/bin/oxitone");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("rejects prerelease formula generation unless --allow-prerelease is passed", () => {
    const dir = mkdtempSync(join(tmpdir(), "oxitone-formula-pre-"));
    try {
      const rejected = spawnSync(
        process.execPath,
        [
          formulaScript,
          "--version",
          "0.2.0-beta.1",
          "--arm64-sha",
          "a".repeat(64),
          "--x64-sha",
          "b".repeat(64),
          "--tap-root",
          dir,
        ],
        { encoding: "utf8" },
      );
      expect(rejected.status).not.toBe(0);
      expect(rejected.stderr).toContain("allow-prerelease");

      execFileSync(
        process.execPath,
        [
          formulaScript,
          "--version",
          "0.2.0-beta.1",
          "--allow-prerelease",
          "--arm64-sha",
          "a".repeat(64),
          "--x64-sha",
          "b".repeat(64),
          "--tap-root",
          dir,
        ],
        { encoding: "utf8" },
      );
      const formula = readFileSync(join(dir, "Formula", "oxitone.rb"), "utf8");
      expect(formula).toContain('version "0.2.0-beta.1"');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
