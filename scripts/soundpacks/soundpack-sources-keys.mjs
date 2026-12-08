import { basename } from "node:path";
import { fetchText, midpointKeyRanges, parseSfz, resolveRemotePath } from "./soundpack-sfz.mjs";

const NOTE_SEMITONES = {
  C: 0,
  "C#": 1,
  Db: 1,
  D: 2,
  "D#": 3,
  Eb: 3,
  E: 4,
  F: 5,
  "F#": 6,
  Gb: 6,
  G: 7,
  "G#": 8,
  Ab: 8,
  A: 9,
  "A#": 10,
  Bb: 10,
  B: 11,
};

function parseMidiKey(token) {
  if (/^\d+$/.test(token)) return Number(token);
  const match = /^([A-G][#b]?)(-?\d+)$/.exec(token);
  if (!match) throw new Error(`Invalid SFZ note token: ${token}`);
  return (Number(match[2]) + 1) * 12 + NOTE_SEMITONES[match[1]];
}

export function buildHeadroomRaw(mic) {
  const roots = Array.from({ length: 30 }, (_, i) => 21 + i * 3);
  const ranges = midpointKeyRanges(roots, 21, 108);
  const layers =
    mic === "CLOSE"
      ? [
          { level: 1, velocityRange: [1, 59], volumeDb: 10.5 },
          { level: 2, velocityRange: [60, 89], volumeDb: 6.5 },
          { level: 3, velocityRange: [90, 105], volumeDb: 4.5 },
          { level: 4, velocityRange: [106, 119], volumeDb: 2.5 },
          { level: 5, velocityRange: [120, 127], volumeDb: 1.5 },
        ]
      : [
          { level: 1, velocityRange: [1, 59], volumeDb: 10.5 },
          { level: 2, velocityRange: [60, 89], volumeDb: 7.0 },
          { level: 3, velocityRange: [90, 105], volumeDb: 5.0 },
          { level: 4, velocityRange: [106, 119], volumeDb: 3.0 },
          { level: 5, velocityRange: [120, 127], volumeDb: 2.5 },
        ];
  const slug = mic === "CLOSE" ? "Close" : "Decca";
  const rawFiles = [];
  const rawRegions = [];
  for (const layer of layers) {
    for (let i = 0; i < roots.length; i++) {
      const root = roots[i];
      const file = `Headroom_${slug}_L${layer.level}_${String(root).padStart(3, "0")}.flac`;
      const remotePath = `Samples/HEADROOM PIANO LEVEL${layer.level} ${mic} ${root}.flac`;
      rawFiles.push({ file, remotePath });
      rawRegions.push({
        file,
        rootKey: root,
        keyRange: ranges[i],
        velocityRange: layer.velocityRange,
        volumeDb: layer.volumeDb,
      });
    }
  }
  return { rawFiles, rawRegions };
}

export function buildKawaiTransform(regions) {
  const sus = regions.filter((r) => r.sample.includes("/Sustains/") && (!r.trigger || r.trigger === "attack"));
  const byRoot = new Map();
  for (const r of sus) {
    const root = Number(r.pitch_keycenter);
    if (!byRoot.has(root)) byRoot.set(root, []);
    byRoot.get(root).push(r);
  }
  const picked = [...byRoot.keys()]
    .filter((root) => root >= 24 && byRoot.get(root).length >= 2 && (root <= 48 || root >= 84 || root % 4 === 0))
    .sort((a, b) => a - b);
  const ranges = midpointKeyRanges(picked, 21, 108);
  const extraByCount = {
    4: { 54: -2.0, 83: -0.3, 106: 1.3, 127: 2.5 },
    3: { 83: -0.5, 106: 1.1, 127: 2.5 },
    2: { 83: 0.5, 127: 2.5 },
  };
  return picked.flatMap((root, i) => {
    const group = byRoot.get(root);
    const extraDb = extraByCount[group.length] ?? {};
    return group.map((r) => ({
      ...r,
      lokey: String(ranges[i][0]),
      hikey: String(ranges[i][1]),
      extraVolumeDb: extraDb[String(r.hivel)] ?? 0,
    }));
  });
}

export function buildGregSullivanSfzRaw(commit, sfzPath, defaultVolumeDb = 0) {
  return async () => {
    const encoded = sfzPath.split("/").map(encodeURIComponent).join("/");
    const url = `https://raw.githubusercontent.com/sfzinstruments/GregSullivan.E-Pianos/${commit}/${encoded}`;
    const body = (await fetchText(url)).replace(/\.\$EXT\b/g, ".flac");
    const regions = parseSfz(body).filter((r) => !r.trigger || r.trigger === "attack");
    const uniqueFiles = new Map();
    const rawRegions = [];
    for (const r of regions) {
      const remotePath = resolveRemotePath(sfzPath, r.default_path ?? "", r.sample);
      const file = basename(remotePath);
      const rootKey = Number(r.key ?? r.pitch_keycenter ?? 60);
      const low = Number(r.key ?? r.lokey ?? rootKey);
      const high = Number(r.key ?? r.hikey ?? rootKey);
      const soft = Math.max(1, Number(r.lovel ?? 1));
      const loud = Math.min(127, Number(r.hivel ?? 127));
      const volumeDb = r.volume !== undefined ? Number(r.volume) : Number(r.group_volume ?? defaultVolumeDb);
      uniqueFiles.set(file, { file, remotePath });
      rawRegions.push({ file, rootKey, keyRange: [low, high], velocityRange: [soft, loud], volumeDb });
    }
    return { rawFiles: [...uniqueFiles.values()], rawRegions };
  };
}

export function buildRhodes3dRaw(commit) {
  return async () => {
    const url = `https://raw.githubusercontent.com/sfzinstruments/jlearman.jRhodes3d/${commit}/jRhodes3d-st-no-xfade.sfz`;
    const body = await fetchText(url);
    let lovel = 1;
    let hivel = 127;
    const uniqueFiles = new Map();
    const rawRegions = [];
    for (const rawLine of body.split(/\r?\n/)) {
      const line = rawLine.replace(/\/\/.*/, "").trim();
      if (!line) continue;
      if (line.startsWith("<group>")) {
        const lo = line.match(/\blovel=(\d+)/);
        const hi = line.match(/\bhivel=(\d+)/);
        if (lo) lovel = Number(lo[1]);
        if (hi) hivel = Number(hi[1]);
      } else if (line.startsWith("<region>")) {
        const sample = line.match(/\bsample=(\S+)/)?.[1];
        const lo = line.match(/\blokey=(\S+)/)?.[1];
        const hi = line.match(/\bhikey=(\S+)/)?.[1];
        const center = line.match(/\bpitch_keycenter=(\S+)/)?.[1];
        if (!sample || !lo || !hi || !center) continue;
        const remotePath = `jRhodes3d-st/${sample}`;
        const file = basename(remotePath);
        uniqueFiles.set(file, { file, remotePath });
        rawRegions.push({
          file,
          rootKey: parseMidiKey(center),
          keyRange: [parseMidiKey(lo), parseMidiKey(hi)],
          velocityRange: [lovel, hivel],
          volumeDb: -2.0,
        });
      }
    }
    return { rawFiles: [...uniqueFiles.values()], rawRegions };
  };
}

export function buildTx81zPianoRaw() {
  const roots = [];
  for (let oct = 0; oct <= 7; oct++) {
    for (const [note, offset] of [
      ["C", 0],
      ["E", 4],
      ["G#", 8],
    ]) {
      const midi = (oct + 2) * 12 + offset;
      if (midi > 108) continue;
      roots.push({ midi, label: `${note}${oct}` });
    }
  }
  const ranges = midpointKeyRanges(
    roots.map((r) => r.midi),
    21,
    108,
  );
  const layers = [
    { vl: 1, velocityRange: [1, 54], volumeDb: 10.5 },
    { vl: 2, velocityRange: [55, 95], volumeDb: 10.5 },
    { vl: 3, velocityRange: [96, 127], volumeDb: 10.5 },
  ];
  const rawFiles = [];
  const rawRegions = [];
  for (const layer of layers) {
    for (let i = 0; i < roots.length; i++) {
      const { midi, label } = roots[i];
      const file = `TX81Z_Piano1_${label}_vl${layer.vl}.wav`;
      const remotePath = `Electrophones/TX81Z/Piano 1/Piano 1_${label}_vl${layer.vl}.wav`;
      rawFiles.push({ file, remotePath });
      rawRegions.push({
        file,
        rootKey: midi,
        keyRange: ranges[i],
        velocityRange: layer.velocityRange,
        volumeDb: layer.volumeDb,
      });
    }
  }
  return { rawFiles, rawRegions };
}
