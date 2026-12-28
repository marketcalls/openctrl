"""Turns one file of the maker into the form that our engine reads: sherpa-onnx, offline, NeMo CTC, 8 bits per weight.

    python -I convert.py <file.nemo> <language, or "multi" for all 22> <folder> [--others]

With --others the folders "exact" and "coarse" next to it get the same model with the weights as they were, and with one
scale for each matrix instead of one for each column. They are only for comparing.
"""

import argparse
import datetime
import hashlib
import json
import pathlib
import sys
import tarfile
import tempfile

import numpy
import onnx
import onnxruntime
import torch
import yaml
from onnx.external_data_helper import set_external_data
from onnxruntime.quantization import QuantType, quantize_dynamic

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from encoder import Encoder, Recognizer  # noqa: E402

PIECES = Recognizer.PIECES
SOURCE = "https://objectstore.e2enetworks.net/indicconformer/models/"
# What the encoder and the features of the engine take for granted. Another value would give a model that hears nonsense.
EXPECTED = {
    "sample_rate": 16000,
    "preprocessor": {"normalize": "per_feature", "window_size": 0.025, "window_stride": 0.01, "window": "hann", "features": 80, "n_fft": 512},
    "encoder": {"feat_in": 80, "feat_out": -1, "ff_expansion_factor": 4, "self_attention_model": "rel_pos", "xscaling": True, "conv_norm_type": "batch_norm", "att_context_size": [-1, -1]},
}


def check(expected, found, where="settings"):
    for name, value in expected.items():
        if isinstance(value, dict):
            check(value, found[name], f"{where}.{name}")
        elif found[name] != value:
            sys.exit(f"error: {where}.{name} is {found[name]!r}, and only {value!r} is known")


def read(path):
    """The settings and the weights. Nothing in the archive is run, and nothing is unpacked by its own name."""
    with tarfile.open(path, "r:") as archive:
        parts = {pathlib.PurePosixPath(part.name).name: part for part in archive if part.isfile()}
        settings = yaml.safe_load(archive.extractfile(parts["model_config.yaml"]))
        weights = torch.load(archive.extractfile(parts["model_weights.ckpt"]), map_location="cpu", weights_only=True)
    check(EXPECTED, settings)
    return settings, weights


def build(settings, weights, language):
    order = list(settings["tokenizer"]["langs"])
    labels = settings["labels"]
    if len(labels) != PIECES * len(order) or labels[::PIECES] != ["<unk>"] * len(order):
        sys.exit("error: the word pieces are not in one block per language")
    head = {name: weights[f"ctc_decoder.decoder_layers.0.{name}"] for name in ("weight", "bias")}
    if language != "multi":
        first = PIECES * order.index(language)
        rows = [*range(first, first + PIECES), PIECES * len(order)]
        head = {name: value[rows] for name, value in head.items()}
        labels, order = labels[first : first + PIECES], [language]

    with torch.device("meta"):
        encoder = Encoder(settings["encoder"])
        last = torch.nn.Conv1d(encoder.size, len(labels) + 1, 1)
    known = {name.removeprefix("encoder."): value for name, value in weights.items() if name.startswith("encoder.")}
    known = {name: value.squeeze(-1) if ".pointwise_conv" in name and value.dim() == 3 else value for name, value in known.items()}
    encoder.load_state_dict(known, strict=True, assign=True)
    last.load_state_dict(head, strict=True, assign=True)
    return Recognizer(encoder, last, len(order)).eval(), order, labels


def export(model, languages, path):
    features = torch.randn(1, 80, 401)
    names = ["audio_signal", "length", "allowed"]
    inputs = (features, torch.tensor([401]), torch.ones(languages, dtype=torch.bool))
    axes = {"audio_signal": {2: "steps"}, "logprobs": {1: "moments_and_name"}, "numbers": {0: "moments"}}
    with torch.inference_mode():
        torch.onnx.export(
            model, inputs, str(path), input_names=names, output_names=["logprobs", "numbers"], dynamic_axes=axes,
            opset_version=17, dynamo=False,
        )


def finish(model, languages, factor):
    """The engine gives two inputs, so the third one becomes a small file next to the model, one byte for each language."""
    graph = model.graph
    graph.input.remove(next(one for one in graph.input if one.name == "allowed"))
    allowed = onnx.TensorProto(name="allowed", data_type=onnx.TensorProto.BOOL, dims=[languages], raw_data=b"\1" * languages)
    set_external_data(allowed, location="languages.bin", offset=0, length=languages)
    allowed.ClearField("raw_data")
    graph.initializer.append(allowed)
    known = {
        "vocab_size": languages * PIECES + 1,
        "subsampling_factor": factor,
        "normalize_type": "per_feature",
        "model_type": "EncDecCTCModelBPE",
        "model_author": "AI4Bharat",
        "license": "MIT",
    }
    del model.metadata_props[:]
    for name, value in known.items():
        model.metadata_props.add(key=name, value=str(value))


def write_texts(folder, order, labels, source):
    (folder / "languages.bin").write_bytes(b"\1" * len(order))
    pieces = [f"<{order[at // PIECES]}>" if at % PIECES == 0 else piece for at, piece in enumerate(labels)]
    lines = [f"{piece} {at}\n" for at, piece in enumerate([*pieces, "<blk>"])]
    (folder / "tokens.txt").write_text("".join(lines), encoding="utf-8")
    (folder / "LICENSE").write_text((HERE / "LICENSE-model").read_text(encoding="utf-8"), encoding="utf-8")
    today = datetime.datetime.now(datetime.timezone.utc).date()
    (folder / "README.md").write_text(
        f"""# IndicConformer for sherpa-onnx

Made by AI4Bharat, MIT license, see LICENSE. The maker's own page: https://github.com/AI4Bharat/IndicConformerASR

- Source: {SOURCE}{source.name}
- SHA-256 of the source: {digest(source)}
- Changed on {today} by scripts/speech-models/convert.py of openctrl: only the encoder and the part for CTC are kept, the
  weights have 8 bits, and the model chooses one of the languages that are allowed in languages.bin.
- Languages, in the order of languages.bin: {" ".join(order)}
""",
        encoding="utf-8",
    )


def try_out(folder, order):
    """Loads the finished file and lets it hear noise: it has to name a language that is allowed, and only that one."""
    (path,) = folder.glob("model*.onnx")
    heard = {"audio_signal": numpy.random.default_rng(1).normal(size=(1, 80, 333)).astype("float32"), "length": numpy.array([333])}
    for at in (0, len(order) - 1):
        (folder / "languages.bin").write_bytes(bytes(one == at for one in range(len(order))))
        session = onnxruntime.InferenceSession(str(path), providers=["CPUExecutionProvider"])
        found, _ = session.run(None, heard)
        block = found[0][:, :-1].max(0).reshape(len(order), PIECES).max(1)
        if found[0][0].argmax() != at * PIECES or (numpy.delete(block, at) > Recognizer.NEVER).any():
            sys.exit(f"error: only {order[at]} was allowed, and the model took something else")
    (folder / "languages.bin").write_bytes(b"\1" * len(order))


def digest(path):
    with open(path, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("language")
    parser.add_argument("folder", type=pathlib.Path)
    parser.add_argument("--others", action="store_true")
    given = parser.parse_args()
    given.folder.mkdir(parents=True)

    settings, weights = read(given.source)
    model, order, labels = build(settings, weights, given.language)
    del weights
    factor = settings["encoder"]["subsampling_factor"]
    with tempfile.TemporaryDirectory(dir=given.folder.parent) as work:
        plain = pathlib.Path(work, "plain.onnx")
        export(model, len(order), plain)
        del model
        kinds = {given.folder: True}
        if given.others:
            kinds[given.folder.parent / "coarse"] = False
        for folder, per_column in kinds.items():
            folder.mkdir(exist_ok=True)
            small = pathlib.Path(work, "small.onnx")
            # Weights from 0 to 255: with a sign, processors without the newer instructions would add up wrong sums.
            quantize_dynamic(plain, small, op_types_to_quantize=["MatMul"], weight_type=QuantType.QUInt8, per_channel=per_column)
            done = onnx.load(small)
            finish(done, len(order), factor)
            onnx.save(done, folder / "model.int8.onnx")
            del done
            write_texts(folder, order, labels, given.source)
            try_out(folder, order)
        if given.others:
            exact = given.folder.parent / "exact"
            exact.mkdir()
            done = onnx.load(plain)
            onnx.save(done, exact / "model.onnx", save_as_external_data=True, location="weights.bin")
            done = onnx.load(exact / "model.onnx", load_external_data=False)
            finish(done, len(order), factor)
            onnx.save(done, exact / "model.onnx")
            write_texts(exact, order, labels, given.source)
            try_out(exact, order)
    files = {path.name: {"bytes": path.stat().st_size, "sha256": digest(path)} for path in sorted(given.folder.iterdir())}
    (given.folder / "files.json").write_text(json.dumps(files, indent=1), encoding="utf-8")
    print(json.dumps(files, indent=1))


if __name__ == "__main__":
    main()
