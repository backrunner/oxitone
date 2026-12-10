import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { OxitoneError } from "@oxitone/protocol";
import { discoverProjectPlugins } from "../../src/source/plugins/plugin-discovery.js";
import { PluginLifecycle } from "../../src/source/plugins/plugin-lifecycle.js";

describe("Cross-package platform plugin discovery and lifecycle rollback", () => {
  it("resolves a companion platform package from node_modules and rejects path escapes", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-plugin-discovery-"));
    try {
      const platformKey = `${process.platform}-${process.arch}`;
      const sha = "a".repeat(64);
      await writeFile(
        join(root, "package.json"),
        JSON.stringify({
          name: "demo-project",
          dependencies: { "@acme/synth": "1.0.0" },
        }),
      );
      const metaPkg = join(root, "node_modules/@acme/synth");
      const platPkg = join(root, "node_modules/@acme/synth-native");
      await mkdir(metaPkg, { recursive: true });
      await mkdir(platPkg, { recursive: true });
      await writeFile(
        join(metaPkg, "package.json"),
        JSON.stringify({
          name: "@acme/synth",
          version: "1.0.0",
          oxitone: { plugins: "./oxitone-plugins.json" },
        }),
      );
      await writeFile(join(platPkg, "package.json"), JSON.stringify({ name: "@acme/synth-native", version: "1.0.0" }));
      await writeFile(join(platPkg, "synth.dylib"), "binary-placeholder");
      await writeFile(
        join(metaPkg, "oxitone-plugins.json"),
        JSON.stringify({
          formatVersion: 1,
          plugins: [
            {
              displayName: "Acme Synth",
              vendor: "Acme",
              manifest: {
                pluginId: "acme.synth",
                pluginVersion: "1.0.0",
                abiMajor: 1,
                abiMinor: 0,
                minHostVersion: "0.1.0",
                kind: "instrument",
                inputLayout: "none",
                outputLayout: "stereo",
                parameters: [],
                sidechainInput: false,
                reportsTail: false,
              },
              platforms: {
                [platformKey]: {
                  package: "@acme/synth-native",
                  library: "./synth.dylib",
                  sha256: sha,
                },
              },
            },
            {
              displayName: "Escaping Plugin",
              vendor: "Acme",
              manifest: {
                pluginId: "acme.escape",
                pluginVersion: "1.0.0",
                abiMajor: 1,
                abiMinor: 0,
                minHostVersion: "0.1.0",
                kind: "effect",
                inputLayout: "stereo",
                outputLayout: "stereo",
                parameters: [],
                sidechainInput: false,
                reportsTail: false,
              },
              platforms: {
                [platformKey]: {
                  package: "@acme/synth-native",
                  library: "../synth/package.json",
                  sha256: sha,
                },
              },
            },
          ],
        }),
      );

      const { plugins } = await discoverProjectPlugins(root);
      expect(plugins).toHaveLength(2);
      const valid = plugins.find((p) => p.entry.pluginId === "acme.synth")!;
      expect(valid.entry.availability).toBe("available");
      expect(valid.entry.libraryPath).toContain("synth-native/synth.dylib");
      expect(valid.registration?.expectedHash).toBe(sha);

      const escaped = plugins.find((p) => p.entry.pluginId === "acme.escape")!;
      expect(escaped.entry.availability).toBe("missing");
      expect(escaped.entry.diagnostic).toContain("escapes");
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });

  it("restores manifests and reports node_modules residue on failed lifecycle tasks", async () => {
    const root = await mkdtemp(join(tmpdir(), "oxitone-plugin-lifecycle-"));
    try {
      const originalPkg = JSON.stringify({ name: "demo", dependencies: {} }, null, 2);
      await writeFile(join(root, "package.json"), originalPkg);
      const lifecycle = new PluginLifecycle(root, {
        async run(_args, cwd) {
          await writeFile(
            join(cwd, "package.json"),
            JSON.stringify({ name: "demo", dependencies: { "@acme/fx": "1.0.0" } }),
          );
          await mkdir(join(cwd, "node_modules/@acme/fx"), { recursive: true });
          await writeFile(join(cwd, "node_modules/@acme/fx/partial.tmp"), "leftover");
          throw new Error("simulated postinstall failure");
        },
      });

      let caught: unknown;
      try {
        await lifecycle.run(
          { kind: "install", packageName: "@acme/fx", version: "1.0.0" },
          new AbortController().signal,
        );
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(OxitoneError);
      const err = caught as OxitoneError;
      expect(err.message).toContain("node_modules residue detected");
      expect(await readFile(join(root, "package.json"), "utf8")).toBe(originalPkg);
      const recovery = (err.details as { recovery?: { restored: string[]; nodeModulesResidue: boolean } })?.recovery;
      expect(recovery?.nodeModulesResidue).toBe(true);
      expect(recovery?.restored).toContain("package.json");
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });
});
