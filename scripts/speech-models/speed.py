"""Time and memory of the engine with one model, in a program that does nothing else.

    python -I speed.py <recordings> <model folder>
"""

import json
import pathlib
import resource
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import numpy  # noqa: E402

from measure import RATE, THREADS, Engine, choose, processor  # noqa: E402

RUNS = 5


def memory():
    """The highest value so far, in MB."""
    return round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * 1024 / 1e6)


def main():
    recordings, folder = map(pathlib.Path, sys.argv[1:])
    sound = numpy.concatenate([sound for *_, sound in choose("ta", recordings, 5)])
    before = memory()
    begin = time.perf_counter()
    engine = Engine(folder)
    loading = time.perf_counter() - begin
    found = {"model": folder.name, "processor": processor(), "threads": THREADS, "loading": round(loading, 2), "memory_before": before}
    found["memory_loaded"] = memory()
    for seconds in (2, 5, 10, 20, 30):
        times = []
        for run in range(RUNS):
            part = numpy.roll(sound, -run * RATE)[: seconds * RATE]
            begin = time.perf_counter()
            engine.hear(part)
            times.append(time.perf_counter() - begin)
        found[f"{seconds}s"] = {"best": round(min(times), 3), "median": round(sorted(times)[RUNS // 2], 3)}
        found[f"memory_{seconds}s"] = memory()
    print(json.dumps(found))


if __name__ == "__main__":
    main()
