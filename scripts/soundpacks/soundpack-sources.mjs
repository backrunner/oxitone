import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { encodeUriPath, fetchText, midpointKeyRanges, parseSfz, resolveRemotePath } from "./soundpack-sfz.mjs";

const REPO_ROOT = fileURLToPath(new URL("../..", import.meta.url));
const SALAMANDER_ASSETS = JSON.parse(
  readFileSync(join(REPO_ROOT, "scripts", "soundpacks", "salamander-assets.json"), "utf8"),
);

export const COMMITS = {
  salamander: "3382bf9496bba2486f5ab0de55a264d1dfc38404",
  headroomPiano: "2a7df3f7252227a3484202c1d61bc1bfe352a971",
  gregSullivanEpianos: "8c3e581acda3594b553948ff0222d4f84a698376",
  jRhodes3d: "4508215a0ec6613a2af19d6f4dc7b329e0e7bba0",
  vcslData: "c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e",
  vcslSfz: "dfcf4a4918771eee884b96ad4493de82ef84daf6",
  uprightKw: "570f6c60ed2eff67accad3b85d5b452e57a3ad28",
  oldPianoFb: "9707673c65d8a52d7b374af807384005564a89f2",
  fmPiano1: "89a92d10b47aea841597408f5cf2e9c8164ecb00",
  osiris: "18c6afccb60cff458edbf7c394571783e074e1e9",
  vscoData: "440300901dfe9275fd84e0b7763af1f8443ae62e",
  vscoSfz: "6dd651d55dde97fd4028699be9d4481f26917891",
  spanishGuitar: "6f4eb1b092acc88f5448cea1a0001bd07b971af8",
  cleanGuitar: "192cf0d9bf2c4ba6ead8e3524ba3f78818e4fe91",
  jazzGuitar: "9a5430a220725ee26f272f62de1381de8da982ed",
  ukulele1: "86d345f6f7b79a106ace98eca0da19b087786dba",
  electricBassYr: "8dcb7ea9116f417273ef8c030d15e7b3aa654301",
  dist1Guitar: "bbae17f0ad16f5edd7ec22178d181f3e3f6696fa",
  dist2Guitar: "21261b8bcb02d1cbf52dc02f1b1636df52d4a947",
  latelyBass: "e27530dec05161ec3b661e86f4feb2065e0675aa",
  mtgSoloSax: "b494d256549b3d088fdec176ce82867f8a1f58b2",
  hangDMinor: "fdeca2ec981ab374607f250bccb1452b531ac13a",
  buttonAccordion: "d70d16456fd99305d1c24c612b205ab38846eb0f",
  glass: "8b2fd2c0dfc334b6c16eaac418c8e73020be1105",
  obxf: "235db5a8b89a75d9ffc8817250c8da6ddf3cb828",
  synthPadChoir: "b801f7fc3eee44f575cd480750aea4f6a16a07a9",
  sweepPad: "ed3e294fcec8c3ea3ec84471f8c7a75bc09eba04",
  fashionbass: "0703973b300a6bacb837602be9b588ab64732a72",
  growlybass: "4f483268fc66b5a6d5781d421c0d11b8d08d3fc6",
  ergoBass: "c3232f03608e07e4e274c8ad9a1a4c32885f75c4",
  emilyGuitar: "b4920dc662fd9cad6dcaccdeecffdd91c8725d8c",
};

export function firstAttackRegion(regions) {
  return regions.filter(
    (r) =>
      (!r.trigger || r.trigger === "attack") &&
      (!r.seq_position || Number(r.seq_position) === 1) &&
      Number(r.lorand ?? 0) === 0,
  );
}

export function extendTopKey(maxKey) {
  return (regions) => {
    let topIdx = 0;
    let topHi = -1;
    for (let i = 0; i < regions.length; i++) {
      const hi = Number(regions[i].hikey ?? regions[i].key ?? regions[i].pitch_keycenter ?? 60);
      if (hi > topHi) {
        topHi = hi;
        topIdx = i;
      }
    }
    return regions.map((r, i) => {
      if (i !== topIdx || topHi >= maxKey) return r;
      const root = Number(r.key ?? r.pitch_keycenter ?? topHi);
      const low = Number(r.lokey ?? r.key ?? root);
      const next = { ...r, pitch_keycenter: String(root), lokey: String(low), hikey: String(maxKey) };
      delete next.key;
      return next;
    });
  };
}

export function buildSalamanderRaw() {
  const layers = [2, 5, 9, 13];
  const roots = [...new Set(SALAMANDER_ASSETS.files.map((f) => f.rootKey))].sort((a, b) => a - b);
  const ranges = midpointKeyRanges(roots, 21, 108);
  const rangeByRoot = new Map(roots.map((r, i) => [r, ranges[i]]));
  const rawFiles = [];
  const rawRegions = [];
  for (let li = 0; li < layers.length; li++) {
    const layer = layers[li];
    const soft = Math.floor((li * 127) / layers.length) + 1;
    const loud = Math.floor(((li + 1) * 127) / layers.length);
    for (const file of SALAMANDER_ASSETS.files.filter((f) => f.layer === layer).sort((a, b) => a.rootKey - b.rootKey)) {
      rawFiles.push({
        file: file.file,
        remotePath: `Samples/${file.file}`,
        expectedSha: file.sha256,
      });
      rawRegions.push({
        file: file.file,
        rootKey: file.rootKey,
        keyRange: rangeByRoot.get(file.rootKey),
        velocityRange: [soft, loud],
        volumeDb: 20 * Math.log10(1.2),
      });
    }
  }
  return { rawFiles, rawRegions };
}

export async function buildSfzPack(cfg) {
  const sfzUrl = `https://raw.githubusercontent.com/${cfg.sourceRepo}/${cfg.sfzCommit ?? cfg.commit}/${encodeUriPath(cfg.sfzPath)}`;
  let regions = parseSfz(await fetchText(sfzUrl));
  if (cfg.filter) regions = cfg.filter(regions);
  if (cfg.transform) regions = cfg.transform(regions);

  const uniqueFiles = new Map();
  const rawRegions = [];
  for (const r of regions) {
    const remotePath = resolveRemotePath(cfg.sfzPath, r.default_path ?? "", r.sample);
    const file = basename(remotePath);
    const rootKey = Number(r.key ?? r.pitch_keycenter ?? 60);
    const low = Number(r.key ?? r.lokey ?? rootKey);
    const high = Number(r.key ?? r.hikey ?? rootKey);
    const soft = Math.max(1, Number(r.lovel ?? 1));
    const loud = Math.min(127, Number(r.hivel ?? 127));
    const volumeDb = Number(r.volume ?? 0) + (r.extraVolumeDb ?? 0);
    if (uniqueFiles.has(file) && uniqueFiles.get(file).remotePath !== remotePath) {
      throw new Error(`Filename collision in ${cfg.id}: ${file}`);
    }
    uniqueFiles.set(file, { file, remotePath });
    rawRegions.push({ file, rootKey, keyRange: [low, high], velocityRange: [soft, loud], volumeDb });
  }
  return { rawFiles: [...uniqueFiles.values()], rawRegions };
}

export function buildSteinwayTransform(regions) {
  const sus = regions.filter((r) => r.sample.includes("/Sus/"));
  const byRoot = new Map();
  for (const r of sus) {
    const root = Number(r.pitch_keycenter);
    if (!byRoot.has(root)) byRoot.set(root, []);
    byRoot.get(root).push(r);
  }
  const allRoots = [...byRoot.keys()].sort((a, b) => a - b);
  const picked = allRoots.filter((_, idx) => idx % 2 === 0 || idx === allRoots.length - 1);
  const ranges = midpointKeyRanges(picked, 21, 108);
  const extraDb = { 65: 20 * Math.log10(0.72), 99: 20 * Math.log10(0.86), 127: 0 };
  return picked.flatMap((root, i) =>
    byRoot.get(root).map((r) => ({
      ...r,
      lokey: String(ranges[i][0]),
      hikey: String(ranges[i][1]),
      extraVolumeDb: extraDb[String(r.hivel)] ?? 0,
    })),
  );
}

export async function buildOsirisRaw() {
  const base = `https://raw.githubusercontent.com/sfzinstruments/Osiris_Piano/${COMMITS.osiris}/Programs/modules/mappings`;
  const dedup = (regs) => {
    const map = new Map();
    for (const r of regs) {
      const root = Number(r.key ?? r.pitch_keycenter ?? 60);
      if (!map.has(root)) map.set(root, r);
    }
    return map;
  };
  const m1 = dedup(parseSfz(await fetchText(`${base}/uc_sus_mica_vl1_map.sfz`)));
  const m2 = dedup(parseSfz(await fetchText(`${base}/uc_sus_mica_vl2_map.sfz`)));
  const roots = [...m1.keys()].sort((a, b) => a - b);
  const ranges = midpointKeyRanges(roots, 21, 108);
  const uniqueFiles = new Map();
  const rawRegions = [];
  for (const [map, velocityRange] of [
    [m1, [1, 63]],
    [m2, [64, 127]],
  ]) {
    for (let i = 0; i < roots.length; i++) {
      const r = map.get(roots[i]);
      const remotePath = resolveRemotePath("Programs/01-natural.sfz", "", r.sample);
      const file = basename(remotePath);
      uniqueFiles.set(file, { file, remotePath });
      rawRegions.push({ file, rootKey: roots[i], keyRange: ranges[i], velocityRange, volumeDb: 0 });
    }
  }
  return { rawFiles: [...uniqueFiles.values()], rawRegions };
}
