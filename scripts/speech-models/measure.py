"""Lets a model recognize test recordings of one language and writes down what it heard. report.py makes the tables.

    python -I measure.py <language> <recordings> <count> <out> --multi <model folder> [--small <folder>] [--exact <folder>]

The words come from the engine that openctrl uses. How well each language fits comes from the same model file, started
directly, because the engine gives only words.
"""

import argparse
import io
import json
import pathlib
import platform
import random
import sys
import tarfile
import time

import kaldi_native_fbank
import numpy
import onnxruntime
import sherpa_onnx
import soundfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from text import UNFAIR, plain  # noqa: E402

RATE = 16000
THREADS = 4
PIECES = 256


def around(sound, before, after):
    """Plain silence around a recording, in seconds."""
    return numpy.pad(sound, (int(before * RATE), int(after * RATE)))


def as_today(sound):
    """What openctrl puts around every recording for the other models."""
    return around(sound, 0.4, 1.0)


def choose(language, folder, count):
    """The same recordings in every run. As many different sentences as possible come first."""
    rows = [line.rstrip("\n").split("\t") for line in open(folder / "test.tsv", encoding="utf-8")]
    rows = [row for row in rows if language == "en" or not UNFAIR.search(row[3])]
    random.Random(1).shuffle(rows)
    seen, first, again = set(), [], []
    for row in rows:
        (again if row[0] in seen else first).append(row)
        seen.add(row[0])
    chosen = {row[1]: row for row in (first + again)[:count]}
    sounds = {}
    with tarfile.open(folder / "test.tar.gz", "r:gz") as archive:
        for part in archive:
            name = pathlib.PurePosixPath(part.name).name
            if part.isfile() and name in chosen:
                sound, rate = soundfile.read(io.BytesIO(archive.extractfile(part).read()), dtype="float32")
                if rate != RATE or sound.ndim != 1:
                    sys.exit(f"error: {name} has {rate} samples a second and the shape {sound.shape}")
                sounds[name] = sound
    if len(sounds) != len(chosen):
        sys.exit(f"error: {len(chosen) - len(sounds)} recordings are missing")
    return [(chosen[name][0], name, chosen[name][3], sounds[name]) for name in sorted(chosen)]


def features(sound):
    """The same numbers that the engine computes for this kind of model."""
    options = kaldi_native_fbank.FbankOptions()
    frame, bands = options.frame_opts, options.mel_opts
    frame.samp_freq, frame.dither, frame.snip_edges = RATE, 0, False
    frame.remove_dc_offset, frame.window_type = False, "hann"
    bands.num_bins, bands.low_freq, bands.high_freq, bands.is_librosa = 80, 0, 0, True
    options.use_log_floor, options.eps = False, 2.0**-24
    fbank = kaldi_native_fbank.OnlineFbank(options)
    fbank.accept_waveform(RATE, sound.tolist())
    fbank.input_finished()
    steps = numpy.array([fbank.get_frame(at) for at in range(fbank.num_frames_ready)], "float32")
    return (steps - steps.mean(0)) / (steps.std(0) + 1e-5)


class Inside:
    """The model without the engine around it: one number for every piece of every language."""

    def __init__(self, folder):
        options = onnxruntime.SessionOptions()
        options.intra_op_num_threads = THREADS
        (path,) = folder.glob("model*.onnx")
        self.session = onnxruntime.InferenceSession(str(path), options, providers=["CPUExecutionProvider"])
        self.pieces = [line.rsplit(" ", 1)[0] for line in open(folder / "tokens.txt", encoding="utf-8")]
        self.order = [piece[1:-1] for piece in self.pieces[::PIECES] if piece != "<blk>"]

    def numbers(self, sound):
        steps = features(sound)
        inputs = {"audio_signal": steps.T[None], "length": numpy.array([len(steps)])}
        return self.session.run(["numbers"], inputs)[0]

    def summary(self, numbers):
        """Per moment: the number of "nothing", and for each language the best piece and all pieces together."""
        pieces = numbers[:, :-1].reshape(len(numbers), len(self.order), PIECES)[:, :, 1:].astype("float64")
        best = pieces.max(-1)
        together = best + numpy.log(numpy.exp(pieces - best[..., None]).sum(-1))
        return numpy.concatenate([numbers[:, -1:], best, together], axis=1).astype("float16")

    def words(self, numbers, language):
        first = PIECES * self.order.index(language)
        rows = numpy.concatenate([numbers[:, first + 1 : first + PIECES], numbers[:, -1:]], axis=1).argmax(1)
        kept = [at for at, before in zip(rows, [-1, *rows]) if at != before and at != PIECES - 1]
        return "".join(self.pieces[first + 1 + at] for at in kept).replace("▁", " ").strip()


class Engine:
    """What openctrl would use. The file languages.bin has to say which languages are allowed before the model is loaded."""

    def __init__(self, folder, allowed=None):
        (path,) = folder.glob("model*.onnx")
        tokens = folder / "tokens.txt"
        order = [line[1:].split(">")[0] for line in open(tokens, encoding="utf-8")][::PIECES][:-1]
        (folder / "languages.bin").write_bytes(bytes(allowed is None or language in allowed for language in order))
        self.recognizer = sherpa_onnx.OfflineRecognizer.from_nemo_ctc(str(path), str(tokens), num_threads=THREADS)

    def hear(self, sound):
        stream = self.recognizer.create_stream()
        stream.accept_waveform(RATE, sound)
        self.recognizer.decode_stream(stream)
        name, _, words = stream.result.text.partition(">")
        return name.strip().lstrip("<"), words.strip()


def speech_only(sound):
    """From just before the first loud moment, because a command starts with the voice and not with silence."""
    size = RATE // 50
    loud = numpy.sqrt((sound[: len(sound) // size * size].reshape(-1, size) ** 2).mean(1))
    start = int(numpy.argmax(loud > 0.1 * numpy.quantile(loud, 0.95)))
    return sound[max(0, start * size - RATE // 10) :]


def processor():
    for line in open("/proc/cpuinfo", encoding="utf-8"):
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.processor()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("language")
    parser.add_argument("recordings", type=pathlib.Path)
    parser.add_argument("count", type=int)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--multi", type=pathlib.Path, required=True)
    parser.add_argument("--small", type=pathlib.Path)
    parser.add_argument("--exact", type=pathlib.Path, help="the model for all with the weights as they were")
    given = parser.parse_args()
    given.out.mkdir(parents=True)
    language = given.language
    chosen = choose(language, given.recordings, given.count)
    rows = [
        {"sentence": sentence, "file": name, "seconds": len(sound) / RATE, "wanted": wanted, "plain": plain(wanted)}
        for sentence, name, wanted, sound in chosen
    ]
    sounds = [sound for *_, sound in chosen]
    seconds = sum(row["seconds"] for row in rows)
    print(f"{language}: {len(rows)} recordings, {seconds:.0f} s, on {processor()}", flush=True)
    took = {}

    def note(name, hear, sounds=sounds):
        begin = time.perf_counter()
        for row, sound in zip(rows, sounds):
            row[name] = hear(sound)
        took[name] = time.perf_counter() - begin
        print(f"{name}: {took[name]:.0f} s", flush=True)

    # The languages, all from one pass per recording.
    inside = Inside(given.multi)
    fits = {}
    voices = [speech_only(sound) for sound in sounds]
    parts = {
        "whole": sounds,
        "3s": [voice[: 3 * RATE] for voice in voices],
        "2s": [voice[: 2 * RATE] for voice in voices],
        "3s_quiet": [as_today(voice[: 3 * RATE]) for voice in voices],
        "3s_little": [around(voice[: 3 * RATE], 0.1, 0.3) for voice in voices],
    }
    shown = [language] if language in inside.order else ["hi", "ta"]
    for part, cut in parts.items():

        def look(sound, part=part):
            numbers = inside.numbers(sound)
            fits.setdefault(part, []).append(inside.summary(numbers))
            return [inside.words(numbers, one) for one in shown]

        note(f"inside_{part}", look, cut)
    del inside
    for part, tables in fits.items():
        lengths = numpy.array([len(table) for table in tables])
        numpy.savez_compressed(given.out / f"fits-{part}.npz", lengths=lengths, table=numpy.concatenate(tables))

    models = {"multi": given.multi, "small": given.small, "exact": given.exact}
    for name, folder in models.items():
        if folder is None or language == "en":
            continue
        engine = Engine(folder, [language])
        note(name, engine.hear)
        if name != "exact":
            note(f"{name}_quiet", engine.hear, [as_today(sound) for sound in sounds])
        del engine
    engine = Engine(given.multi)
    for part, cut in parts.items():
        note(f"free_{part}", engine.hear, cut)
    del engine

    about = {"language": language, "processor": processor(), "seconds": seconds, "took": took, "rows": rows}
    (given.out / "heard.json").write_text(json.dumps(about, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
