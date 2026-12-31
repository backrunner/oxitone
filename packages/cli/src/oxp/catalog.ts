import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import {
  checkOxpHost,
  discoverAllOxpPlugins,
  scanOxpPlugins,
  generateProjectPluginsDts,
  loadProjectOxpManifest,
  resolveProjectOxpDependencies,
  type DiscoveredOxp,
} from "@oxitone/oxp";
import { compareSemver, parseSemver, pluginHostRange } from "@oxitone/protocol";

function isSupported(item: DiscoveredOxp) {
  try {
    checkOxpHost(item.manifest);
    return true;
  } catch {
    return false;
  }
}

export async function cmdList(args: string[], usage: () => never): Promise<void> {
  let projectRoot = process.cwd();
  let globalOnly = false;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--global-only") globalOnly = true;
    else usage();
  }
  const { plugins: items } = await scanOxpPlugins(globalOnly ? undefined : projectRoot);
  const summary = items.map((item) => ({
    pluginId: item.manifest.plugin.pluginId,
    hostRange: pluginHostRange(item.manifest.plugin),
    compatible: isSupported(item),
    pluginVersion: item.manifest.plugin.pluginVersion,
    displayName: item.manifest.plugin.displayName,
    vendor: item.manifest.plugin.vendor,
    kind: item.manifest.plugin.kind,
    origin: item.origin,
    format: item.format,
    targets: Object.keys(item.manifest.targets).sort(),
    path: item.path,
  }));
  console.log(JSON.stringify({ plugins: summary }, null, 2));
}

export async function cmdTypegen(args: string[], usage: () => never): Promise<void> {
  let projectRoot = process.cwd();
  let outOverride: string | undefined;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--project") projectRoot = resolve(args[++i] ?? usage());
    else if (args[i] === "--out" || args[i] === "-o") outOverride = resolve(args[++i] ?? usage());
    else usage();
  }
  const config = await loadProjectOxpManifest(projectRoot);
  const locked = await resolveProjectOxpDependencies(projectRoot, config);
  const candidates = (await discoverAllOxpPlugins(projectRoot, config)).filter(isSupported);
  candidates.sort((a, b) =>
    a.origin === b.origin
      ? compareSemver(parseSemver(b.manifest.plugin.pluginVersion)!, parseSemver(a.manifest.plugin.pluginVersion)!)
      : a.origin === "project"
        ? -1
        : 1,
  );
  const discovered = [...locked, ...candidates];
  const uniqueIds = new Set(discovered.map((d) => d.manifest.plugin.pluginId));
  const dts = generateProjectPluginsDts(discovered.map((d) => d.manifest));
  const outFile = outOverride ?? join(projectRoot, ".oxitone", "plugins.d.ts");
  await mkdir(dirname(outFile), { recursive: true });
  await writeFile(outFile, dts, "utf8");
  console.log(JSON.stringify({ output: outFile, pluginCount: uniqueIds.size }, null, 2));
}
