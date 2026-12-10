import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { afterEach, describe, expect, it } from "vitest";
import { Project } from "@oxitone/core";
import { currentTargetId, defaultBinaryFilename, inspectOxp } from "@oxitone/oxp";
import { oxpPackConfigSchema, pluginManifestSchema, pluginUiManifestSchema } from "@oxitone/protocol";
import { runOxpCommand } from "../../src/oxp.js";

const cleanup: string[] = [];
afterEach(async () => {
  for (const dir of cleanup.splice(0).reverse()) {
    await rm(dir, { recursive: true, force: true });
  }
});

describe("OXP CLI init, convert, config-pack, and Project.withLoadBuiltins", () => {
  it("scaffolds compiling C and Rust ABI 1.0 plugins, packs from config, and converts solid <-> bundle", async () => {
    const dir = await mkdtemp(join(tmpdir(), "oxitone-oxp-init-"));
    cleanup.push(dir);
    const repo = fileURLToPath(new URL("../../../../", import.meta.url));

    // 1. Scaffold Rust instrument and verify manifest, UI, and pack config schemas.
    const rustDir = join(dir, "rust-synth");
    await runOxpCommand([
      "init",
      "acme.init.synth",
      "--dir",
      rustDir,
      "--lang",
      "rust",
      "--kind",
      "instrument",
      "--name",
      "ACME Synth",
      "--vendor",
      "ACME",
    ]);
    const rustManifest = pluginManifestSchema.parse(JSON.parse(await readFile(join(rustDir, "manifest.json"), "utf8")));
    expect(rustManifest.kind).toBe("instrument");
    expect(rustManifest.maxPolyphony).toBe(1);
    pluginUiManifestSchema.parse(JSON.parse(await readFile(join(rustDir, "ui/panel.json"), "utf8")));
    oxpPackConfigSchema.parse(JSON.parse(await readFile(join(rustDir, "oxp-pack.json"), "utf8")));
    expect(await readFile(join(rustDir, "src/lib.rs"), "utf8")).toContain("export_plugin!");

    // 2. Scaffold C effect, compile it with host cc, pack via --config, convert solid <-> bundle,
    //    and load it into Project.withLoadBuiltins(false) (verifying loadBuiltins plumbing).
    const cDir = join(dir, "c-gain");
    await runOxpCommand([
      "init",
      "acme.init.gain",
      "--dir",
      cDir,
      "--lang",
      "c",
      "--name",
      "ACME C Gain",
      "--vendor",
      "ACME",
    ]);
    const target = currentTargetId();
    const binName = defaultBinaryFilename("acme_init_gain", target);
    await mkdir(join(cDir, "build"), { recursive: true });
    await promisify(execFile)("cc", [
      "-std=c11",
      "-shared",
      "-fPIC",
      "-O2",
      "-Wall",
      "-Wextra",
      "-Werror",
      "-I",
      join(repo, "include"),
      join(cDir, "src/plugin.c"),
      "-o",
      join(cDir, "build", binName),
    ]);

    await runOxpCommand(["pack", "--config", join(cDir, "oxp-pack.json")]);
    const solidOut = join(cDir, "acme.init.gain.oxp");
    expect((await stat(solidOut)).isFile()).toBe(true);
    const solidInfo = await inspectOxp(solidOut);
    expect(solidInfo.format).toBe("solid");
    expect(solidInfo.hasDeclarativeUi).toBe(true);

    const bundleOut = join(cDir, "acme.init.gain.bundle.oxp");
    await runOxpCommand(["convert", solidOut, bundleOut, "--format", "bundle"]);
    expect((await stat(bundleOut)).isDirectory()).toBe(true);
    const bundleInfo = await inspectOxp(bundleOut);
    expect(bundleInfo.format).toBe("bundle");
    expect(bundleInfo.manifest.plugin.pluginId).toBe("acme.init.gain");

    // Verify Project.withLoadBuiltins(false) registers & pins the scaffolded C plugin cleanly.
    const project = new Project({ name: "Init Test", seed: 1 }).withLoadBuiltins(false).withPluginPolicy("any");
    expect(project.loadBuiltins).toBe(false);
    const reg = project.registerOxp({ path: solidOut });
    expect(reg.pluginId).toBe("acme.init.gain");
    expect(reg.format).toBe("solid");
  });
});
