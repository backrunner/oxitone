# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "scipy", "soundfile"]
# ///
"""Compare stereo WAVs and separately supplied public preview audio. No device playback."""
import argparse
import hashlib
import json
from pathlib import Path
from math import gcd

import numpy as np
import soundfile as sf
from scipy.signal import resample_poly

RATE = 48000
N = 2048
FREQS = np.fft.rfftfreq(N, 1 / RATE)


def db(value):
    return round(float(10 * np.log10(max(value, 1e-10))), 2)


def measure(path):
    audio, sr = sf.read(path, always_2d=True)
    assert audio.shape[1] in (1, 2) and np.isfinite(audio).all()
    if sr != RATE:
        common = gcd(sr, RATE)
        audio = resample_poly(audio, RATE // common, sr // common, axis=0)
    # A -35 dB gate relative to each clip's loudest frame removes gaps and tails.
    frames = np.lib.stride_tricks.sliding_window_view(audio, N, axis=0)[::512]
    power = np.mean(frames ** 2, axis=(1, 2))
    assert power.max() > 1e-10
    active = power > power.max() * 10 ** (-3.5)
    spectrum = np.sum(abs(np.fft.rfft(frames[active] * np.hanning(N))) ** 2, axis=(0, 1))
    total = spectrum.sum()

    def band(lo, hi):
        return db(spectrum[(FREQS >= lo) & (FREQS < hi)].sum() / total)

    mono = np.mean(audio, axis=1)
    return {
        "lowDb": band(30, 150),
        "presenceDb": band(2500, 6000),
        "airDb": band(6000, 15000),
        "centroidHz": round(float(np.dot(spectrum, FREQS) / total)),
        "crestDb": db(np.max(audio ** 2) / power[active].mean()),
        "monoDb": db(np.mean(mono ** 2) / np.mean(audio ** 2)),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--previews", type=Path, help="List of public preview metadata with numeric IDs")
    args = parser.parse_args()
    results = []
    if args.previews:
        for row in json.loads(args.previews.read_text()):
            path = args.root / (row["id"] + ".mp3")
            results.append({**row, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(), **measure(path)})
    else:
        for path in sorted(args.root.rglob("*.snapshot.json")):
            wav = path.with_suffix("").with_suffix(".wav")
            results.append({"id": wav.stem, **measure(wav)})
    assert results
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
