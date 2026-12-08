import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const CALIBRATION_PATH = fileURLToPath(new URL("./soundpack-calibration.json", import.meta.url));
let cachedCalibration;

function loadCalibration() {
  if (cachedCalibration !== undefined) return cachedCalibration;
  cachedCalibration = existsSync(CALIBRATION_PATH) ? JSON.parse(readFileSync(CALIBRATION_PATH, "utf8")) : {};
  return cachedCalibration;
}

/** Apply deterministic non-destructive sample preprocessing and region tuning/gain calibration to a synced manifest. */
export function applySoundpackCalibration(manifest) {
  const pack = loadCalibration()[manifest.id];
  if (!pack) return manifest;

  const keyRange = pack.keyRange ?? manifest.keyRange;
  const defaults = pack.loop ? { ...manifest.defaults, loop: pack.loop } : manifest.defaults;

  const fileDiffs = pack.files ?? {};
  const files = manifest.files.map((file) => {
    const diff = fileDiffs[file.file];
    if (!diff) return file;
    return {
      ...file,
      ...(diff.startFrame === undefined ? {} : { startFrame: diff.startFrame }),
      ...(diff.endFrame === undefined ? {} : { endFrame: diff.endFrame }),
      ...(diff.removeDc === true ? { removeDc: true } : {}),
      ...(diff.declip === true ? { declip: true } : {}),
      ...(diff.fadeInFrames === undefined ? {} : { fadeInFrames: diff.fadeInFrames }),
      ...(diff.fadeOutFrames === undefined ? {} : { fadeOutFrames: diff.fadeOutFrames }),
      ...(diff.normalizePeakDb === undefined ? {} : { normalizePeakDb: diff.normalizePeakDb }),
    };
  });

  const regionDiffs = pack.regions ?? {};
  const regions = manifest.regions.map((region, index) => {
    const diff = regionDiffs[String(index)];
    if (!diff) return region;
    return {
      ...region,
      ...(diff.rootKey === undefined ? {} : { rootKey: diff.rootKey }),
      ...(diff.keyRange === undefined ? {} : { keyRange: diff.keyRange }),
      ...(diff.gain === undefined ? {} : { gain: diff.gain }),
      ...(diff.tuneCents === undefined ? {} : { tuneCents: diff.tuneCents }),
    };
  });

  return { ...manifest, keyRange, defaults, files, regions };
}
