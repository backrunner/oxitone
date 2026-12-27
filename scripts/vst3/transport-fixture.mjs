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
