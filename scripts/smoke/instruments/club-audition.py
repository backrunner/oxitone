# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "scipy", "soundfile", "pyloudnorm"]
# ///
"""Build matched solo, arrangement and optional old/new clips from offline Oxitone renders."""
import argparse
import json
from pathlib import Path

import numpy as np
import pyloudnorm as pyln
import soundfile as sf
from scipy.signal import resample_poly

RATE = 48000
METER = pyln.Meter(RATE)
ROOT = Path("target/examples")
BANK = ROOT / "genre-bank"
TARGET = -22
PACKS = {
    "tidalGrid": ["floorquake", "riotVowel", "flashCrush", "arenaCall"],
    "criticalMass": ["coreBreach", "slagHammer", "deepReactor", "blackRotor"],
    "highline": ["overpass", "amberRain", "festivalFlags", "beaconLine"],
    "chromeBounce": ["elasticClub", "springHeel", "tinRoof", "skipJack"],
    "openSky": ["starlitRain", "dayglowStack", "polarLights", "auroraRush"],
}
CHORDS = ["cloudLifts", "ribbonChop", "skylineLift", "velourWave"]


def reel(name, segments):
    audio = []
    labels = []
    position = 0
    for title, path in segments:
        clip, sr = sf.read(path, always_2d=True)
        assert sr == RATE and clip.shape[1] == 2 and np.isfinite(clip).all()
        # Remove possible tail discontinuities where the render window ends.
        clip[-720:] *= np.linspace(1, 0, 720)[:, None]
        level = METER.integrated_loudness(clip)
        clip *= 10 ** ((TARGET - level) / 20)
        peak = 20 * np.log10(np.max(np.abs(resample_poly(clip, 4, 1, axis=0))))
        assert peak < -1, (title, peak)
        labels.append({
            "title": title,
            "start": round(position / RATE, 4),
            "frames": len(clip),
            "gainDb": round(TARGET - level, 3),
            "peak4xDb": round(float(peak), 3),
        })
        audio.extend([clip, np.zeros((14400, 2))])
        position += len(clip) + 14400
    path = ROOT / (name + ".wav")
    sf.write(path, np.concatenate(audio[:-1]), RATE, subtype="PCM_24")
    # Confirm the loudness of each decoded section after quantization.
    data, _ = sf.read(path)
    offset = 0
    for entry in labels:
        end = offset + entry["frames"]
        measured = METER.integrated_loudness(data[offset:end])
        assert abs(measured - TARGET) < 0.01
        entry["lufs"] = round(float(measured), 3)
        offset = end + 14400
    path.with_suffix(".json").write_text(json.dumps(labels, indent=2) + "\n")
    print(name, len(labels), "sections", len(data) / RATE, "seconds")


def score(root, key):
    doc = json.loads((root / (key + ".snapshot.json")).read_text())
    return (doc["tempoMap"], doc["seed"], doc["sampleRate"], doc["blockSize"],
            [(p["lengthBeats"], p["notes"]) for p in doc["patterns"]],
            [{k: v for k, v in clip.items() if not k.endswith("Id") and k != "id"}
             for clip in doc["patternClips"]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, help="Saved folder of previous Open Sky WAVs and snapshots")
    args = parser.parse_args()
    catalog = json.loads((BANK / "catalog.json").read_text())
    entries = {row["id"]: row for row in catalog}
    reel("Club-Showcase", [(p, ROOT / "club" / (p + ".wav")) for p in PACKS])
    solos = []
    for pack, keys in PACKS.items():
        for key in keys:
            row = entries[key]
            assert row["packageId"] == pack
            solos.append((row["name"], BANK / row["genre"] / (key + ".wav")))
    reel("Club-Solos", solos)
    if args.before:
        pairs = []
        current = BANK / "futureBass"
        for key in CHORDS:
            assert score(args.before, key) == score(current, key), key
            for version, folder in [("A", args.before), ("B", current)]:
                pairs.append((entries[key]["name"] + " " + version, folder / (key + ".wav")))
        reel("Open-Sky-AB", pairs)


if __name__ == "__main__":
    main()
