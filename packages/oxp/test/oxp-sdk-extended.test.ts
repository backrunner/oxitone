import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  convertOxp,
  currentTargetId,
  inspectOxp,
  listOxpEntries,
  listOxpPresets,
  loadProjectOxpManifest,
  openOxp,
  packOxp,
  packOxpFromConfig,
  readOxpPreset,
  readOxpResource,
  resolveProjectOxp,
} from "../src/index.js";
import { oxpPluginSpecSchema, pluginUiManifestSchema } from "@oxitone/protocol";

const cleanup: string[] = [];
afterEach(async () => {
  for (const dir of cleanup.splice(0).reverse()) {
    await rm(dir, { recursive: true, force: true });
  }
});

const SAMPLE_MANIFEST = {
  pluginId: "acme.sdk.gain",
  pluginVersion: "1.0.0",
  abiMajor: 3 as const,
  abiMinor: 0,
  minHostVersion: "0.1.0",
  kind: "effect" as const,
  inputLayout: "stereo" as const,
  outputLayout: "stereo" as const,
  sidechainInput: false,
  reportsTail: false,
  parameters: [
    {
      id: "gain",
      label: "Gain",
      unit: "db" as const,
      min: -24,
      max: 24,
      default: 0,
      smoothing: "one-pole" as const,
      rate: "control" as const,
      automation: true,
      mapping: "linear" as const,
    },
  ],
};

const SAMPLE_UI = pluginUiManifestSchema.parse({
  uiVersion: "1.0",
  pluginId: "acme.sdk.gain",
  pluginVersion: "1.0.0",
  title: "ACME Gain",
  size: { width: 440, height: 280 },
  pages: [
    {
      id: "main",
      title: "Main",
      groups: [{ id: "g", title: "Gain", columns: 1, controls: [{ kind: "knob", parameter: "gain", label: "Gain" }] }],
    },
  ],
});

describe("@oxitone/oxp extended SDK (convert, presets, resources, project loader, pack config)", () => {
  it("converts solid <-> bundle losslessly and reads presets & resources", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-ext-"));
    cleanup.push(dir);
    const target = currentTargetId();
    const binBytes = Buffer.from([0xcf, 0xfa, 0xed, 0xfe, 1, 2, 3, 4]);
    const resBytes = Buffer.from([10, 20, 30, 40, 50]);

    const solidPath = join(dir, "acme.sdk.gain.solid.oxp");
    const bundlePath = join(dir, "acme.sdk.gain.bundle.oxp");
    const roundtripPath = join(dir, "acme.sdk.gain.rt.oxp");

    const packed = await packOxp({
      outputPath: solidPath,
      format: "solid",
      plugin: oxpPluginSpecSchema.parse({ ...SAMPLE_MANIFEST, displayName: "ACME Gain", vendor: "ACME" }),
      targets: [{ target, bytes: binBytes }],
      ui: { declarative: SAMPLE_UI as unknown as Record<string, unknown> },
      presets: [{ id: "boost", name: "Boost +6 dB", data: { parameters: { gain: 6 } } }],
      resources: [{ entry: "resources/curve.bin", bytes: resBytes }],
    });

    const asBundle = await convertOxp(solidPath, bundlePath, { format: "bundle" });
    expect(asBundle.format).toBe("bundle");
    const bundlePkg = await openOxp(bundlePath);
    expect(listOxpEntries(bundlePkg)).toContain("resources/curve.bin");
    expect(listOxpPresets(bundlePkg).map((p) => p.id)).toEqual(["boost"]);
    expect(await readOxpPreset(bundlePkg, "boost")).toEqual({ parameters: { gain: 6 } });
    expect(await readOxpPreset(bundlePkg, "missing")).toBeUndefined();
    expect(Buffer.from(await readOxpResource(bundlePkg, "resources/curve.bin"))).toEqual(resBytes);

    const backToSolid = await convertOxp(bundlePath, roundtripPath, { format: "solid" });
    expect(backToSolid.oxpSha256).toBe(packed.oxpSha256);
    await expect(convertOxp(solidPath, solidPath, { format: "bundle" })).rejects.toThrow();
  });

  it("packs from oxp-pack.json and resolves project manifest in one call", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-proj-"));
    cleanup.push(dir);
    const target = currentTargetId();

    const pluginSrc = join(dir, "plugin-src");
    await mkdir(join(pluginSrc, "build"), { recursive: true });
    await writeFile(join(pluginSrc, "manifest.json"), JSON.stringify(SAMPLE_MANIFEST, null, 2));
    await writeFile(join(pluginSrc, "panel.json"), JSON.stringify(SAMPLE_UI, null, 2));
    await writeFile(join(pluginSrc, "preset.json"), JSON.stringify({ parameters: { gain: 3 } }));
    await writeFile(join(pluginSrc, "ir.bin"), Buffer.from([1, 2, 3, 4]));
    await writeFile(join(pluginSrc, "build", "lib.bin"), Buffer.from([9, 8, 7, 6]));
    const configPath = join(pluginSrc, "oxp-pack.json");
    await writeFile(
      configPath,
      JSON.stringify(
        {
          manifest: "manifest.json",
          out: "../proj/plugins/acme.sdk.gain.oxp",
          format: "solid",
          displayName: "ACME Gain",
          vendor: "ACME",
          ui: "panel.json",
          targets: { [target]: "build/lib.bin" },
          presets: [{ id: "warm", name: "Warm +3", path: "preset.json" }],
          resources: { "resources/ir.bin": "ir.bin" },
        },
        null,
        2,
      ),
    );

    const projectRoot = join(dir, "proj");
    await mkdir(join(projectRoot, "plugins"), { recursive: true });
    const packed = await packOxpFromConfig(configPath);
    const verified = await inspectOxp(packed.outputPath);
    expect(verified.presetCount).toBe(1);
    expect(verified.hasDeclarativeUi).toBe(true);

    await writeFile(
      join(projectRoot, "oxitone.json"),
      JSON.stringify(
        {
          formatVersion: 1,
          entry: "src/song.ts",
          plugins: {
            policy: "any",
            loadBuiltins: false,
            resolveGlobal: false,
            dependencies: {
              "acme.sdk.gain": {
                version: "^1.0.0",
                sha256: verified.oxpSha256,
              },
            },
          },
        },
        null,
        2,
      ),
    );

    const cfg = await loadProjectOxpManifest(projectRoot);
    expect(cfg?.plugins?.loadBuiltins).toBe(false);
    const resolved = await resolveProjectOxp(projectRoot);
    expect(resolved.policy).toBe("any");
    expect(resolved.loadBuiltins).toBe(false);
    expect(resolved.registerOptions).toHaveLength(1);
    expect(resolved.registerOptions[0]!.expectedOxpHash).toBe(verified.oxpSha256);
    expect(resolved.pluginUis).toHaveLength(1);
    expect(resolved.pluginUis[0]!.pluginId).toBe("acme.sdk.gain");
  });
});
