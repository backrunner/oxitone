import { createHash } from "node:crypto";
import { posix } from "node:path";

export function sha256(buf) {
  return createHash("sha256").update(buf).digest("hex");
}

export function encodeUriPath(path) {
  return path
    .split("/")
    .map((part) => encodeURIComponent(part))
    .join("/");
}

export async function fetchText(url) {
  const res = await fetch(url, { signal: AbortSignal.timeout(30_000) });
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`);
  return res.text();
}

export function parseSfz(body) {
  const clean = body.replace(/\/\/[^\r\n]*/g, "");
  const tokens = [...clean.matchAll(/<(control|global|master|group|region)>|([a-zA-Z0-9_]+)=([^\r\n<]+)/g)];
  let control = {};
  let global = {};
  let master = {};
  let group = {};
  let current = null;
  let target = null;
  const regions = [];
  const flush = () => {
    if (current && current.sample) {
      regions.push({
        ...global,
        ...master,
        ...group,
        ...current,
        default_path: control.default_path ?? "",
      });
    }
    current = null;
  };
  for (const match of tokens) {
    if (match[1]) {
      flush();
      const tag = match[1];
      if (tag === "control") target = control = {};
      else if (tag === "global") {
        global = {};
        master = {};
        group = {};
        target = global;
      } else if (tag === "master") {
        master = {};
        group = {};
        target = master;
      } else if (tag === "group") {
        group = {};
        target = group;
      } else if (tag === "region") {
        current = {};
        target = current;
      }
    } else if (target) {
      const key = match[2].trim();
      const value = match[3].trim();
      if (key !== "sample" && key !== "default_path" && value.includes("=")) {
        for (const sub of `${key}=${value}`.matchAll(/([a-zA-Z0-9_]+)=([^\s=]+)/g)) {
          target[sub[1]] = sub[2];
        }
      } else {
        target[key] = value;
      }
    }
  }
  flush();
  return regions;
}

export function resolveRemotePath(sfzPath, defaultPath, samplePath) {
  const sfzDir = posix.dirname(sfzPath);
  const cleanDefault = defaultPath.replace(/\\/g, "/");
  const cleanSample = samplePath.replace(/\\/g, "/");
  return posix.normalize(posix.join(sfzDir === "." ? "" : sfzDir, cleanDefault, cleanSample));
}

export function midpointKeyRanges(sortedRoots, minKey, maxKey) {
  return sortedRoots.map((root, i) => {
    const low = i === 0 ? minKey : Math.max(minKey, Math.floor((sortedRoots[i - 1] + root) / 2) + 1);
    const high = i + 1 < sortedRoots.length ? Math.min(maxKey, Math.floor((root + sortedRoots[i + 1]) / 2)) : maxKey;
    if (low > high) throw new Error(`Empty midpoint range for root ${root}: [${low}, ${high}]`);
    return [low, high];
  });
}

export function wavPeakLinear(buffer) {
  if (buffer.toString("ascii", 0, 4) !== "RIFF" || buffer.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("Expected RIFF/WAVE file");
  }
  let fmt = null;
  let data = null;
  let offset = 12;
  while (offset + 8 <= buffer.length) {
    const id = buffer.toString("ascii", offset, offset + 4);
    const size = buffer.readUInt32LE(offset + 4);
    const body = buffer.subarray(offset + 8, offset + 8 + size);
    if (id === "fmt ") {
      let tag = body.readUInt16LE(0);
      const channels = body.readUInt16LE(2);
      const bits = body.readUInt16LE(14);
      if (tag === 0xfffe && body.length >= 40) tag = body.readUInt16LE(24);
      fmt = { tag, channels, bits };
    } else if (id === "data") {
      data = body;
    }
    offset += 8 + size + (size & 1);
  }
  if (!fmt || !data) throw new Error("Missing fmt/data chunk");
  const step = fmt.bits / 8;
  let peak = 0;
  for (let i = 0; i + step <= data.length; i += step) {
    let val = 0;
    if (fmt.tag === 1 && fmt.bits === 8) val = Math.abs((data[i] - 128) / 128);
    else if (fmt.tag === 1 && fmt.bits === 16) val = Math.abs(data.readInt16LE(i) / 32768);
    else if (fmt.tag === 1 && fmt.bits === 24) {
      const raw = data[i] | (data[i + 1] << 8) | (data[i + 2] << 16);
      const signed = raw & 0x800000 ? raw | ~0xffffff : raw;
      val = Math.abs(signed / 8388608);
    } else if (fmt.tag === 1 && fmt.bits === 32) val = Math.abs(data.readInt32LE(i) / 2147483648);
    else if (fmt.tag === 3 && fmt.bits === 32) val = Math.abs(data.readFloatLE(i));
    else if (fmt.tag === 3 && fmt.bits === 64) val = Math.abs(data.readDoubleLE(i));
    if (val > peak) peak = val;
  }
  return peak;
}

export function assertValidRegions(id, regions) {
  if (regions.length < 1 || regions.length > 256) {
    throw new Error(`${id}: region count ${regions.length} outside 1..256`);
  }
  const grid = new Uint8Array(128 * 128);
  for (const r of regions) {
    const [lo, hi] = r.keyRange;
    const [soft, loud] = r.velocityRange;
    if (
      !Number.isInteger(lo) ||
      !Number.isInteger(hi) ||
      !Number.isInteger(soft) ||
      !Number.isInteger(loud) ||
      lo < 0 ||
      hi > 127 ||
      lo > hi ||
      soft < 1 ||
      loud > 127 ||
      soft > loud
    ) {
      throw new Error(`${id}: invalid range key=[${lo},${hi}] vel=[${soft},${loud}]`);
    }
    if (
      !Number.isInteger(r.rootKey) ||
      r.rootKey < 0 ||
      r.rootKey > 127 ||
      !Number.isFinite(r.gain) ||
      r.gain < 0 ||
      r.gain > 4
    ) {
      throw new Error(`${id}: invalid rootKey=${r.rootKey} or gain=${r.gain}`);
    }
    if (r.role !== undefined && !["kick", "snare", "hat", "tom", "cymbal", "perc"].includes(r.role)) {
      throw new Error(`${id}: invalid role=${r.role}`);
    }
    if (r.pan !== undefined && (!Number.isFinite(r.pan) || r.pan < -1 || r.pan > 1)) {
      throw new Error(`${id}: invalid pan=${r.pan}`);
    }
    if (
      r.tuneSemitones !== undefined &&
      (!Number.isFinite(r.tuneSemitones) || r.tuneSemitones < -24 || r.tuneSemitones > 24)
    ) {
      throw new Error(`${id}: invalid tuneSemitones=${r.tuneSemitones}`);
    }
    if (r.chokeGroup !== undefined && (!Number.isInteger(r.chokeGroup) || r.chokeGroup < 0 || r.chokeGroup > 16)) {
      throw new Error(`${id}: invalid chokeGroup=${r.chokeGroup}`);
    }
    for (let k = lo; k <= hi; k++) {
      for (let v = soft; v <= loud; v++) {
        if (grid[k * 128 + v]) {
          throw new Error(`${id}: overlapping region at key=${k} vel=${v} (${r.file})`);
        }
        grid[k * 128 + v] = 1;
      }
    }
  }
}
