// A large synchronous stdin write can stall while FFmpeg waits for EOF on
// macOS. Pass interleaved float32 PCM in a seekable file.
import { rmSync, writeFileSync } from "node:fs";

export function writePcmFixture(ffmpeg, path, rate, data, layout = "stereo", codec = "pcm_f32le") {
  const source = path + ".f32le";
  writeFileSync(source, data, { flag: "wx" });
  try {
    ffmpeg(["-f", "f32le", "-ar", String(rate), "-channel_layout", layout, "-i", source, "-c:a", codec, path]);
  } finally {
    rmSync(source, { force: true });
  }
}
