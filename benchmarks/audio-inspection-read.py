"""Compare local model readings of the same arrangements. Pass --audio for an audio/vision model."""
import argparse
import hashlib
import json
from itertools import product
from importlib.metadata import version
from pathlib import Path
from time import monotonic

from PIL import Image
from mlx_vlm import generate, load
from mlx_vlm.prompt_utils import apply_chat_template
from mlx_vlm.utils import load_config


QUESTION = (
    "The stereo mix contains two sources named A and B. Their buses have matching names. "
    "Identify (late) the source that first plays at bar 2, (decays) the source whose sound "
    "fades strongly while its MIDI key is still held, and (indirect) the source whose bus "
    "is audible but reaches Master only through another bus. Use only supplied evidence. "
    "Use '?' when an identity cannot be established. Return only a JSON object with keys "
    "late, decays, indirect, each with a string value A, B, or ?."
)
CASES = ["one", "two", "three", "four", "five", "six", "seven", "eight"]


def paired_audio(clips, path):
    import numpy as np
    import soundfile as sf

    parts = []
    for clip in clips:
        with sf.SoundFile(clip["path"]) as source:
            rate = source.samplerate
            source.seek(clip["startFrame"])
            parts.append(source.read(round(1.25 * rate), dtype="float32"))
            parts.append(np.zeros((rate // 4, source.channels), dtype="float32"))
    sf.write(path, np.concatenate(parts[:-1]), rate, subtype="FLOAT")


def answer_grammar(tokenizer):
    """Constrain only the response format. All 27 A/B/unknown assignments remain possible."""
    import mlx.core as mx

    next_ids = {}
    for values in product(("A", "B", "?"), repeat=3):
        text = json.dumps(dict(zip(("late", "decays", "indirect"), values)))
        ids = tokenizer.encode(text, add_special_tokens=False) + [tokenizer.eos_token_id]
        for n, token in enumerate(ids):
            next_ids.setdefault(tuple(ids[:n]), set()).add(token)
    prompt_length = None

    def mask(tokens, logits):
        nonlocal prompt_length
        if prompt_length is None:
            prompt_length = tokens.size
        prefix = tuple(tokens[prompt_length:].tolist())
        allowed = mx.array(sorted(next_ids.get(prefix, {tokenizer.eos_token_id})))
        result = mx.full_like(logits, -float("inf"))
        result[:, allowed] = logits[:, allowed]
        return result
    return mask


def read_case(model, processor, config, folder, conditions, constrained):
    data = json.loads((folder / "input.json").read_text())
    spectrum = folder / "spectrum.png"
    with Image.open(data["image"]) as im:
        im.crop((0, 0, im.width, 370)).save(spectrum)
    audio = folder / "A-then-B.wav"
    if "audio" in conditions:
        paired_audio(data["clips"], audio)
    rows = []
    for condition in conditions:
        extra = ""
        if condition == "evidence":
            extra = "Aligned observations (null dBFS = digital silence here): " + json.dumps(data["evidence"])
        elif condition in ("observations", "audio"):
            extra = data["observations"]
        media = {}
        if condition == "audio":
            extra += "\nThe audio contains the first 1.25 s of each source's held note, A then B, separated by 0.25 s."
            media["audio"] = [str(audio)]
        question = extra + "\n" + QUESTION
        prompt = apply_chat_template(processor, config, question, num_images=1, num_audios=int(bool(media)))
        if constrained:
            media["logits_processors"] = [answer_grammar(processor.tokenizer)]
        started = monotonic()
        result = generate(model, processor, prompt, image=[str(spectrum)], max_tokens=100, temperature=0.0, **media)
        if result.prompt_tokens > 3072:
            raise ValueError(f"input budget exceeded: {result.prompt_tokens}")
        raw = result.text.strip()
        try:
            answers = json.loads(raw[raw.index("{"):raw.rindex("}") + 1])
        except (ValueError, TypeError):
            answers = {}
        key = json.loads((folder / "key.json").read_text())
        rows.append(dict(
            case=folder.name, condition=condition, prompt=question, raw=raw, key=key,
            correct=sum(answers.get(k) == v for k, v in key.items()),
            abstentions=sum(answers.get(k) == "?" for k in key),
            promptTokens=result.prompt_tokens, outputTokens=result.generation_tokens,
            seconds=round(monotonic() - started, 2),
        ))
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("model", type=Path)
    parser.add_argument("--model-id", required=True, help="registered model name and weight revision")
    parser.add_argument("--audio", action="store_true")
    parser.add_argument("--constrained", action="store_true", help="require valid JSON while allowing every answer")
    args = parser.parse_args()
    model, processor = load(str(args.model))
    config = load_config(str(args.model))
    order = ["spectrum", "evidence", "observations"]
    if args.audio:
        order.append("audio")
    rows = []
    for index, case in enumerate(CASES):
        conditions = order[index % len(order):] + order[:index % len(order)]
        rows.extend(read_case(model, processor, config, args.directory / case, conditions, args.constrained))
    weights = {}
    for path in sorted(args.model.glob("*.safetensors")):
        with path.open("rb") as file:
            weights[path.name] = hashlib.file_digest(file, "sha256").hexdigest()
    report = dict(model=args.model_id, weights=weights, mlxVlm=version("mlx-vlm"), constrained=args.constrained,
                  temperature=0, inputLimit=3072, outputLimit=100, results=rows)
    kind = "audio" if args.audio else "vision"
    suffix = "-constrained" if args.constrained else ""
    name = f"{kind}-model{suffix}-results.json"
    (args.directory / name).write_text(json.dumps(report, indent=2) + "\n")
    for condition in order:
        chosen = [r for r in rows if r["condition"] == condition]
        print(condition, sum(r["correct"] for r in chosen), "/", 3 * len(chosen),
              "with", sum(r["abstentions"] for r in chosen), "abstentions")


if __name__ == "__main__":
    main()
