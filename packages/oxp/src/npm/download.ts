import { oxpError, decodeUtf8Strict } from "../format.js";
import { collect } from "../registry-source.js";
import { verifyOxpTarball } from "./archive.js";
import { ARCHIVE_LIMIT, NPM_REGISTRY, parseOxpPackageSpec } from "./profile.js";

/** Always use public npm over HTTPS. No workspace config, credentials, lifecycle hooks or dependency resolution. */
export async function downloadOxpNpm(spec: string, directory: string, expectedIntegrity?: string) {
  const { name, version } = parseOxpPackageSpec(spec);
  const location = NPM_REGISTRY + name.replace("/", "%2f") + "/" + version;
  const metadata = JSON.parse(
    decodeUtf8Strict(await collect(location, 1024 ** 2, AbortSignal.timeout(15000)), "npm metadata"),
  );
  const url = NPM_REGISTRY + name + "/-/" + name.split("/")[1] + "-" + version + ".tgz";
  const integrity = metadata?.dist?.integrity;
  if (
    metadata?.name !== name ||
    metadata?.version !== version ||
    metadata?.dist?.tarball !== url ||
    typeof integrity !== "string" ||
    !/^sha512-[A-Za-z0-9+/]{86}==$/.test(integrity) ||
    (expectedIntegrity !== undefined && expectedIntegrity !== integrity) ||
    metadata.deprecated
  )
    throw oxpError("npm metadata rejected for " + spec);
  const bytes = await collect(url, ARCHIVE_LIMIT, AbortSignal.timeout(90000));
  return verifyOxpTarball(bytes, spec, directory, integrity);
}
