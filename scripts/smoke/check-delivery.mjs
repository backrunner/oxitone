// Read-only verification of the decoded delivery file, independent of the render
// graph. FFmpeg only writes floating-point PCM to a pipe and levels to stderr.
import { execFileSync, spawn } from "node:child_process";
import { statSync } from "node:fs";
import { resolve } from "node:path";
import { once } from "node:events";

const localInput = ["-protocol_whitelist", "file", "-format_whitelist", "wav,aiff,flac,mp3,ogg,mov,aac"];

function probe(file, inputOptions) {
  const json = execFileSync(
    "ffprobe",
    [
      "-v",
      "error",
      ...inputOptions,
      "-select_streams",
      "a:0",
      "-show_entries",
      "stream=codec_name,sample_rate,channels,bits_per_sample,bits_per_raw_sample",
      "-of",
      "json",
      file,
    ],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] },
  );
  const stream = JSON.parse(json).streams[0];
  if (!stream || !Number(stream.sample_rate) || !stream.channels) throw new Error("Missing audio stream");
  const codec = stream.codec_name;
  const lossless = codec.startsWith("pcm_") || codec === "flac" || codec === "alac";
  const bits = Number(stream.bits_per_raw_sample) || Number(stream.bits_per_sample);
  return {
    codec,
    sampleRate: Number(stream.sample_rate),
    channels: stream.channels,
    sourceBitDepth: lossless && bits ? bits : undefined,
  };
}

function measureSamples() {
  let carry = Buffer.alloc(0);
  let samples = 0,
    aboveFullScaleSamples = 0,
    peak = 0;
  return {
    read(chunk) {
      const bytes = carry.length ? Buffer.concat([carry, chunk]) : chunk;
      const end = bytes.length - (bytes.length % 8);
      for (let i = 0; i < end; i += 8) {
        const value = Math.abs(bytes.readDoubleLE(i));
        peak = Math.max(peak, value);
        if (value > 1) aboveFullScaleSamples++;
      }
      samples += end / 8;
      carry = bytes.subarray(end);
    },
    finish(channels) {
      if (!samples || carry.length || samples % channels) throw new Error("Missing or partial PCM frames");
      if (!Number.isFinite(peak)) throw new Error("Decoded non-finite audio");
      return { frames: samples / channels, aboveFullScaleSamples, samplePeakDbfs: peak ? 20 * Math.log10(peak) : null };
    },
  };
}

function level(log, pattern) {
  const value = pattern.exec(log)?.[1];
  if (value === "-inf") return null;
  if (!Number.isFinite(Number(value))) throw new Error("FFmpeg did not return a complete meter summary");
  return Number(value);
}

async function checkFile(path, ceilingDbtp) {
  const file = resolve(path);
  if (!statSync(file).isFile()) throw new Error("Expected a regular file");
  let inputOptions = localInput;
  let metadata;
  try {
    metadata = probe(file, inputOptions);
  } catch (error) {
    // FFmpeg can tie the MP3 and H.263 probe scores on a five-packet MP3.
    // Retry only an explicitly named MP3. The decoder must still accept it.
    if (!/\.mp3$/i.test(file) || error.code === "ENOENT") throw error;
    inputOptions = [...localInput, "-f", "mp3"];
    metadata = probe(file, inputOptions);
  }
  const { sampleRate, channels } = metadata;
  // Keep the original sample clock and float64 precision on the counting branch.
  // Pad both ends of the independent 4x branch so short transients are included.
  const filter = [
    "[0:a:0]aformat=sample_fmts=dbl,asplit=2[pcm][peak]",
    "[pcm]ebur128=framelog=verbose[out]",
    "[peak]adelay=64S:all=1,apad=pad_len=64,aresample=" +
      sampleRate * 4 +
      ":osf=dbl:filter_size=48:cutoff=1:filter_type=kaiser:kaiser_beta=12," +
      "astats=measure_overall=Peak_level:measure_perchannel=none,anullsink",
  ].join(";");
  const child = spawn(
    "ffmpeg",
    [
      "-nostdin",
      "-hide_banner",
      "-nostats",
      "-xerror",
      ...inputOptions,
      "-i",
      file,
      "-filter_complex",
      filter,
      "-map",
      "[out]",
      "-c:a",
      "pcm_f64le",
      "-f",
      "f64le",
      "pipe:1",
    ],
    { stdio: ["ignore", "pipe", "pipe"] },
  );
  const meter = measureSamples();
  let log = "";
  child.stdout.on("data", meter.read);
  child.stderr.setEncoding("utf8").on("data", (s) => {
    log = (log + s).slice(-16384);
  });
  const [status] = await once(child, "close");
  if (status !== 0) throw new Error("FFmpeg decoding failed. " + log.trim().slice(-600));

  const pcm = meter.finish(channels);
  const oversampled = level(log.slice(log.lastIndexOf("Parsed_astats_")), /Peak level dB:\s*(-?[\d.]+|-inf)/);
  const integrated = level(log.slice(log.lastIndexOf("Summary:")), /\bI:\s*(-?[\d.]+|-inf)\s+LUFS/);
  if (oversampled === null && pcm.samplePeakDbfs !== null) throw new Error("Missing oversampled peak");
  const truePeakDbtp = pcm.samplePeakDbfs === null ? null : Math.max(pcm.samplePeakDbfs, oversampled);
  return {
    path,
    ...metadata,
    ...pcm,
    durationSeconds: pcm.frames / sampleRate,
    integratedLufs: pcm.samplePeakDbfs === null ? null : integrated,
    truePeakDbtp,
    ceilingDbtp,
    exceedsCeiling: truePeakDbtp !== null && truePeakDbtp > ceilingDbtp,
  };
}

const paths = process.argv.slice(2);
if (paths[0] === "--") paths.shift();
const gate = paths[0] === "--ceiling";
const ceiling = gate ? Number(paths[1]) : 0;
const validCeiling = !gate || (paths[1]?.trim() && Number.isFinite(ceiling));
if (gate) paths.splice(0, 2);
if (!validCeiling || !paths.length || paths[0].startsWith("--")) {
  console.error("Usage: pnpm check:delivery [--ceiling dBTP] file [file ...]");
  process.exitCode = 1;
} else {
  for (const path of paths) {
    try {
      const result = await checkFile(path, ceiling);
      console.log(JSON.stringify(result));
      if (gate && result.exceedsCeiling) process.exitCode ??= 2;
    } catch (error) {
      console.log(JSON.stringify({ path, error: error.message }));
      process.exitCode = 1;
    }
  }
}
