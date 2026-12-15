# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "scipy", "pyloudnorm", "soundfile"]
# ///
"""Level-match the files made by compare-vital.mjs, without compression or playback."""
import argparse
import json
from pathlib import Path

import numpy as np
import pyloudnorm as pyln
import soundfile as sf
from scipy.signal import resample_poly

RATE = 48000
TARGET = -22
METER = pyln.Meter(RATE)


def db(power):
    return float(10 * np.log10(max(1e-14, power)))


def band_levels(samples):
    """Relative spectral energy over the steady 100–800 ms portion of each note."""
    report = {}
    for index, hz in enumerate((55, 220, 440, 1760)):
        start = RATE * index + RATE // 10
        frame = samples[start:start + 7 * RATE // 10, 0]
        spectrum = abs(np.fft.rfft(frame * np.hanning(len(frame)))) ** 2
        bins = np.fft.rfftfreq(len(frame), 1 / RATE)
        assert abs(bins[spectrum.argmax()] - hz) < 1.5
        report[hz] = {
            "centroidHz": float(np.dot(spectrum, bins) / spectrum.sum()),
            "relative16to20kDb": db(spectrum[(bins >= 16000) & (bins < 20000)].sum() / spectrum.sum()),
        }
    return report


def decay(samples):
    """Average normalized amplitude of four strikes in 20 ms windows."""
    notes = samples[:4 * RATE, 0].reshape(4, RATE)
    rms = np.sqrt(np.mean(notes[:, :15360].reshape(4, 16, 960) ** 2, axis=2))
    return np.mean(rms / rms[:, :1], axis=0)


def measure(folder, test, engine):
    raw, rate = sf.read(folder / f"{test}-{engine}.wav")
    assert rate == RATE and raw.shape == (int(4.3 * RATE), 2)
    assert np.isfinite(raw).all()
    before = METER.integrated_loudness(raw)
    matched = raw * (10 ** ((TARGET - before) / 20))
    peak = np.max(np.abs(resample_poly(matched, 4, 1, axis=0)))
    assert 0.01 < peak < 0.93
    info = {
        "rawLufs": float(before),
        "gainDb": float(TARGET - before),
        "oversampledPeakDb": db(peak**2),
    }
    if test == "saw":
        info["notes"] = band_levels(matched)
    if test == "stack":
        left, right = matched.T
        info["sideToMidDb"] = db(np.sum((left - right) ** 2) / np.sum((left + right) ** 2))
    if test == "pluck":
        info["decayRms"] = decay(matched).tolist()
    return info, matched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, nargs="?", default=Path("target/examples/vital-ab"))
    args = parser.parse_args()
    output = args.folder / "matched"
    output.mkdir(exist_ok=True)
    reference = json.loads((args.folder / "reports.json").read_text())
    record = {"plugin": reference["selected"], "sha256": reference["sha256"], "tests": {}}
    segments = []
    for test in ("saw", "stack", "pluck"):
        pair = {}
        tracks = []
        for engine in ("reference", "oxitone"):
            info, audio = measure(args.folder, test, engine)
            path = output / f"{test}-{engine}.wav"
            sf.write(path, audio, RATE, subtype="PCM_24")
            rendered, _ = sf.read(path)
            info["matchedLufs"] = float(METER.integrated_loudness(rendered))
            assert abs(info["matchedLufs"] - TARGET) < 0.01
            pair[engine] = info
            tracks.extend([rendered, np.zeros((RATE // 5, 2))])
        pair["before"], _ = measure(args.folder, test, "baseline")
        if test == "pluck":
            for engine in pair:
                diff = np.subtract(pair[engine]["decayRms"], pair["reference"]["decayRms"])
                pair[engine]["decayRmse"] = float(np.mean(diff**2)**0.5)
        record["tests"][test] = pair
        segments.append(np.concatenate(tracks))

    (output / "measurements.json").write_text(json.dumps(record, indent=2, allow_nan=False) + "\n")

    sf.write(args.folder.parent / "Oxitone-Vial-AB.wav", np.concatenate(segments), RATE, subtype="PCM_24")


if __name__ == "__main__":
    main()
