"""Time and memory of the engine with one model, in a program that does nothing else.

    python -I speed.py <model folder> <speech.wav> [<recordings>]

With recordings it first makes the 30 s of speech, so that other computers can use exactly the same.
"""

import json
import pathlib
import platform
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import numpy  # noqa: E402
import soundfile  # noqa: E402

from measure import RATE, THREADS, Engine, choose  # noqa: E402

RUNS = 5


def memory():
    """The highest value so far, in MB. Windows has no such call in Python, so nothing is said there."""
    try:
        import resource
    except ImportError:
        return None
    highest = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return round(highest / 1e6 if sys.platform == "darwin" else highest * 1024 / 1e6)


def processor():
    if sys.platform == "darwin":
        return subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True, check=True).stdout.strip()
    if sys.platform == "linux":
        lines = open("/proc/cpuinfo", encoding="utf-8").read().split("\n")
        return next(line.split(":", 1)[1].strip() for line in lines if line.startswith("model name"))
    return platform.processor()


def main():
    folder, speech = map(pathlib.Path, sys.argv[1:3])
    if len(sys.argv) > 3:
        sound = numpy.concatenate([sound for *_, sound in choose("ta", pathlib.Path(sys.argv[3]), 5)])
        soundfile.write(speech, sound[: 30 * RATE], RATE, subtype="PCM_16")
    sound, _ = soundfile.read(speech, dtype="float32")
    before = memory()
    begin = time.perf_counter()
    engine = Engine(folder, ["ta"])
    loading = time.perf_counter() - begin
    found = {"model": folder.name, "system": platform.platform(terse=True), "processor": processor(), "threads": THREADS}
    found |= {"loading": round(loading, 2), "MB before": before, "MB loaded": memory()}
    for seconds in (2, 5, 10, 20, 30):
        times = []
        for run in range(RUNS):
            part = numpy.roll(sound, -run * RATE)[: seconds * RATE]
            begin = time.perf_counter()
            engine.hear(part)
            times.append(time.perf_counter() - begin)
        found[f"{seconds} s"] = f"{min(times):.2f} ({sorted(times)[RUNS // 2]:.2f})"
    found["MB highest"] = memory()
    # The other systems have to hear the same.
    found["heard"] = " ".join(engine.hear(sound[: 5 * RATE]))
    print(json.dumps(found))


if __name__ == "__main__":
    main()
