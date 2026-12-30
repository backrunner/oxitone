import { copyFile, mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

// Read Cargo's artifact path so a redirected target directory cannot leave us using an old fixture.
export function buildTransportFixture() {
  const output = execFileSync(
    "cargo",
    [
      "build",
      "--release",
      "--locked",
      "--manifest-path",
      "crates/vst3-host/tests/fixtures/transport-plugin/Cargo.toml",
      "--target-dir",
      "target/vst3-transport-fixture",
      "--message-format=json-render-diagnostics",
    ],
    { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
  );
  for (const line of output.trim().split("\n")) {
    const result = JSON.parse(line);
    if (result.reason !== "compiler-artifact" || result.target.name !== "oxitone_vst3_transport_fixture") continue;
    const library = result.filenames.find((name) => name.endsWith(".dylib"));
    if (library) return library;
  }
  throw new Error("Cargo did not produce the VST3 transport fixture dylib");
}

/** Private, local bundle used by both configuration and native panel tests. */
export async function configurationFixture(root) {
  const bundlePath = join(root, "Configuration.vst3");
  await mkdir(join(bundlePath, "Contents", "MacOS"), { recursive: true });
  await copyFile(buildTransportFixture(), join(bundlePath, "Contents", "MacOS", "Configuration"));
  await writeFile(
    join(bundlePath, "Contents", "Info.plist"),
    `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>Configuration</string><key>CFBundleIdentifier</key><string>dev.oxitone.configuration-fixture</string><key>CFBundlePackageType</key><string>BNDL</string></dict></plist>`,
  );
  return bundlePath;
}
