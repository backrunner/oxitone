import { encodeUriPath, fetchText, midpointKeyRanges } from "./soundpack-sfz.mjs";
import { COMMITS } from "./soundpack-sources.mjs";

export function expandMidpointRange(minKey, maxKey) {
  return (regions) => {
    const sorted = [...regions].sort(
      (a, b) => Number(a.key ?? a.pitch_keycenter ?? 60) - Number(b.key ?? b.pitch_keycenter ?? 60),
    );
    const roots = sorted.map((r) => Number(r.key ?? r.pitch_keycenter ?? 60));
    const ranges = midpointKeyRanges(roots, minKey, maxKey);
    return sorted.map((r, i) => {
      const next = {
        ...r,
        pitch_keycenter: String(roots[i]),
        lokey: String(ranges[i][0]),
        hikey: String(ranges[i][1]),
      };
      delete next.key;
      return next;
    });
  };
}

export function clampKeyRange(minKey, maxKey) {
  return (regions) =>
    regions
      .map((r) => {
        const root = Number(r.key ?? r.pitch_keycenter ?? 60);
        const lo = Math.max(minKey, Number(r.key ?? r.lokey ?? root));
        const hi = Math.min(maxKey, Number(r.key ?? r.hikey ?? root));
        if (lo > hi) return null;
        const next = { ...r, pitch_keycenter: String(root), lokey: String(lo), hikey: String(hi) };
        delete next.key;
        return next;
      })
      .filter(Boolean);
}

export function karoryferMelodicTransform(folderPrefix, { octaveShift = 0, dedupFirst = false } = {}) {
  const normPrefix = folderPrefix.toLowerCase().replace(/\\/g, "/");
  return (regions) => {
    const melodic = regions.filter((r) => {
      if (r.trigger && r.trigger !== "attack") return false;
      const sample = (r.sample ?? "").toLowerCase().replace(/\\/g, "/");
      if (!sample.startsWith(normPrefix)) return false;
      if (!dedupFirst) {
        if (r.seq_position && Number(r.seq_position) !== 1) return false;
        if (Number(r.lorand ?? 0) !== 0) return false;
      }
      return true;
    });

    const seen = new Set();
    const out = [];
    for (const r of melodic) {
      const shift = octaveShift * 12;
      const root = Number(r.key ?? r.pitch_keycenter ?? 60) + shift;
      const lo = Number(r.key ?? r.lokey ?? root - shift) + shift;
      const hi = Number(r.key ?? r.hikey ?? root - shift) + shift;
      const lovel = Math.max(1, Number(r.lovel ?? 1));
      const hivel = Math.min(127, Number(r.hivel ?? 127));
      const slot = `${lo}:${hi}:${lovel}:${hivel}`;
      if (dedupFirst && seen.has(slot)) continue;
      seen.add(slot);
      const next = {
        ...r,
        pitch_keycenter: String(root),
        lokey: String(lo),
        hikey: String(hi),
        lovel: String(lovel),
        hivel: String(hivel),
      };
      delete next.key;
      out.push(next);
    }
    return out;
  };
}

export async function buildMtgSaxRaw(prefix, layers) {
  const baseUrl = `https://raw.githubusercontent.com/sfzinstruments/MTG.SoloSax/${COMMITS.mtgSoloSax}/${encodeUriPath("MTG Solo Saxophones")}`;
  const uniqueFiles = new Map();
  const rawRegions = [];

  for (const [layer, lovel, hivel] of layers) {
    const body = await fetchText(`${baseUrl}/Data/${prefix}_${layer}_rr1.txt`);
    for (const rawLine of body.split(/\r?\n/)) {
      const line = rawLine.replace(/\/\/.*/, "").trim();
      if (!line.startsWith("<region>")) continue;
      const keyMatch = line.match(/\bkey=(\d+)/);
      const sampleMatch = line.match(/\bsample=([^\s]+)/);
      if (!keyMatch || !sampleMatch) continue;
      const key = Number(keyMatch[1]);
      const tuneMatch = line.match(/\btune=(-?\d+(?:\.\d+)?)/);
      const volMatch = line.match(/\bvolume=(-?\d+(?:\.\d+)?)/);
      const tuneCents = tuneMatch ? Number(tuneMatch[1]) : 0;
      const semitoneShift = Math.abs(tuneCents) >= 50 ? Math.round(tuneCents / 100) : 0;
      const rootKey = key - semitoneShift;
      const file = sampleMatch[1].replace(/\.\$EXT$/i, ".flac");
      const remotePath = `MTG Solo Saxophones/Samples/${file}`;
      uniqueFiles.set(file, { file, remotePath });
      rawRegions.push({
        file,
        rootKey,
        keyRange: [key, key],
        velocityRange: [lovel, hivel],
        volumeDb: volMatch ? Number(volMatch[1]) : 0,
      });
    }
  }
  return { rawFiles: [...uniqueFiles.values()], rawRegions };
}

export async function buildButtonAccordionRaw() {
  const sfzUrl = `https://raw.githubusercontent.com/freepats/button-accordion-HN/${COMMITS.buttonAccordion}/${encodeUriPath("PRESET Button Accordion HN tuned.sfz")}`;
  const body = await fetchText(sfzUrl);
  const uniqueFiles = new Map();
  const rawRegions = [];
  let inRelease = false;

  for (const rawLine of body.split(/\r?\n/)) {
    const line = rawLine.replace(/\/\/.*/, "").trim();
    if (line.includes("trigger=release")) inRelease = true;
    if (inRelease || !line.startsWith("<region>")) continue;
    const sampleMatch = line.match(/\bsample=(.+?\.flac)\b/i);
    const centerMatch = line.match(/\bpitch_keycenter=(\d+)/);
    const loMatch = line.match(/\blokey=(\d+)/);
    const hiMatch = line.match(/\bhikey=(\d+)/);
    if (!sampleMatch || !centerMatch || !loMatch || !hiMatch) continue;
    const file = sampleMatch[1].trim();
    const rootKey = Number(centerMatch[1]);
    const lo = Math.max(43, Number(loMatch[1]));
    const hi = Math.min(86, Number(hiMatch[1]));
    uniqueFiles.set(file, { file, remotePath: file });
    rawRegions.push({
      file,
      rootKey,
      keyRange: [lo, hi],
      velocityRange: [1, 127],
      volumeDb: 0,
    });
  }
  return { rawFiles: [...uniqueFiles.values()], rawRegions };
}
