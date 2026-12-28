"""Makes tables from what measure.py wrote down.

    python -I report.py <folder with one folder per language> [speed.jsonl]
"""

import json
import pathlib
import random
import sys

import numpy

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from text import mistakes, plain  # noqa: E402

ALL = "as bn brx doi kok gu hi kn ks mai ml mr mni ne or pa sa sat sd ta te ur".split()
# The same as SURE_ENOUGH in encoder.py, which cannot be imported here without a large library.
SURE_ENOUGH = -0.2
QUIET = {"whole_quiet": "Whole recording", "3s_quiet": "First 3 s", "2s_quiet": "First 2 s"}
PARTS = QUIET | {"whole": "Whole, no quiet", "3s": "3 s, no quiet", "2s": "2 s, no quiet"}
# What a person might switch on.
CHOICES = [
    "ta hi", "te hi", "bn hi", "mr hi", "hi ur", "ta te ml kn", "ta en", "hi en",
    "ta hi en", "te hi en", "bn hi en", "mr hi en", "gu hi en", "kn hi en", "ml hi en", "pa hi en", "or hi en",
]


def table(head, rows):
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(str(cell) for cell in row) + " |")
    print()


def rate(rows, name):
    """Wrong words and letters per 100, and how far chance alone could move the words (95 of 100 draws)."""
    counts = {}
    for row in rows:
        counts.setdefault(row["sentence"], []).append(mistakes(row["wanted"], row[name][1]))
    groups = [numpy.sum(group, axis=0) for group in counts.values()]
    total = numpy.sum(groups, axis=0)
    draw = random.Random(1)
    drawn = []
    for _ in range(1000):
        one = numpy.sum(draw.choices(groups, k=len(groups)), axis=0)
        drawn.append(100 * one[0] / one[1])
    low, high = numpy.quantile(drawn, [0.025, 0.975])
    return 100 * total[0] / total[1], (high - low) / 2, 100 * total[2] / total[3]


def read_once(rows):
    """Some speakers read their sentence two to four times, and the text has it once. That is no mistake of the model."""
    letters = [(len(plain(row["multi"][1]).replace(" ", "")), len(row["plain"].replace(" ", ""))) for row in rows]
    return [row for row, (heard, wanted) in zip(rows, letters) if heard <= 1.5 * wanted]


def errors(found):
    print("## Mistakes\n\nWrong words ± what chance can do / wrong letters, per 100.\n")
    models = {
        "multi_quiet": "One for all",
        "small_quiet": "Small",
        "multi": "One for all, without quiet",
        "exact_quiet": "One for all, weights as they were",
    }
    every, once = [], []
    for name, about in found.items():
        if name in ("en", "sd"):  # The model writes Sindhi in Devanagari, and the test texts are in Arabic letters.
            continue
        for into, rows in ((every, about["rows"]), (once, read_once(about["rows"]))):
            rates = [rate(rows, model) if model in rows[0] else None for model in models]
            cells = [f"{one[0]:.1f} ± {one[1]:.1f} / {one[2]:.1f}" if one else "" for one in rates]
            into.append([name, len(rows), len({row["sentence"] for row in rows}), *cells])
    head = ["Language", "Recordings", "Sentences", *models.values()]
    table(head, every)
    print("Without recordings in which the sentence is read more than once:\n")
    table(head, once)
    print("Seconds of work for one second of recording, 4 threads:\n")
    rows = []
    for name, about in found.items():
        length = about["seconds"] + 1.4 * len(about["rows"])
        work = {"One for all": about["took"]["free_whole_quiet"], "Small": about["took"].get("small_quiet")}
        rows.append([name, about["processor"], *(f"{took / length:.3f}" if took else "" for took in work.values())])
    table(["Language", "Processor", *work], rows)


def certainty(rule, stored, columns):
    """How well each allowed language fits one recording. The columns of the file are explained in measure.py."""
    nothing = stored[:, :1].astype("float64")
    best = stored[:, 1 : 1 + len(ALL)].astype("float64")[:, columns]
    together = stored[:, 1 + len(ALL) :].astype("float64")[:, columns]
    every = numpy.logaddexp(together, nothing)
    if rule == "sounds and silence":  # The one in the model file.
        return (numpy.maximum(best, nothing) - every).mean(0)
    if rule == "sounds only":
        heard = best > nothing
        return numpy.where(heard.any(0), ((best - every) * heard).sum(0) / numpy.maximum(heard.sum(0), 1), -99.0)
    # Only moments in which at least one language hears something.
    busy = (best > nothing).any(1)
    if not busy.any():
        busy[:] = True
    if rule == "moments with a sound in any language":
        return (numpy.maximum(best, nothing) - every)[busy].mean(0)
    if rule == "highest number":
        return best[busy].mean(0)
    share = together - numpy.logaddexp(numpy.logaddexp.reduce(together, axis=1, keepdims=True), nothing)
    return share[busy].mean(0)


RULES = ["sounds and silence", "sounds only", "moments with a sound in any language", "highest number", "share of all languages"]


def load(folder):
    found = {}
    for path in sorted(folder.rglob("heard.json")):
        about = json.loads(path.read_text(encoding="utf-8"))
        about["fits"] = {}
        for part in PARTS:
            with numpy.load(path.parent / f"fits-{part}.npz") as stored:
                about["fits"][part] = numpy.split(stored["table"], numpy.cumsum(stored["lengths"])[:-1])
        about["certainty"] = {
            (rule, part): numpy.array([certainty(rule, one, range(len(ALL))) for one in about["fits"][part]])
            for rule in RULES[:2]
            for part in PARTS
        }
        found[about["language"]] = about
    return found


def right(rule, found, part, allowed):
    columns = [ALL.index(one) for one in allowed]
    shares = []
    for name in allowed:
        if name in found:
            stored = found[name]["certainty"].get((rule, part))
            if stored is None or rule in RULES[2:]:
                values = numpy.array([certainty(rule, one, columns) for one in found[name]["fits"][part]])
            else:
                values = stored[:, columns]
            shares.append(numpy.mean(values.argmax(1) == allowed.index(name)))
    return 100 * numpy.mean(shares)


def as_model(about, part, allowed):
    """What the model file answers with these languages allowed: a name, or "en" if it is not sure enough of any."""
    columns = [ALL.index(one) for one in allowed]
    taken = about["certainty"][RULES[0], part][:, columns].argmax(1)
    sure = about["certainty"][RULES[1], part][:, columns][numpy.arange(len(taken)), taken]
    return [allowed[one] for one in taken], ["en" if value < SURE_ENOUGH else allowed[one] for one, value in zip(taken, sure)]


def confusion(answers):
    columns = sorted({one for taken in answers.values() for one in taken})
    rows = []
    for name, taken in answers.items():
        shares = [100 * taken.count(one) / len(taken) for one in columns]
        rows.append([name, *(f"{share:.0f}" if share else "" for share in shares)])
    table(["Spoken", *columns], rows)


def languages(found):
    spoken = [one for one in found if one != "en"]
    print("## Noticing the language\n\nRight out of 100, the mean of the spoken languages, with all 22 allowed.\n")
    table(["Average certainty over", *PARTS.values()], [[rule, *(f"{right(rule, found, part, ALL):.1f}" for part in PARTS)] for rule in RULES])
    for part, title in QUIET.items():
        print(f"### {title}: what is taken for what, all 22 allowed, out of 100\n")
        confusion({name: as_model(about, part, ALL)[0] for name, about in found.items()})
    print("### Only a few languages allowed, right out of 100\n\n“en” is right if the model names no language.\n")
    rows = []
    for choice in CHOICES:
        wanted = choice.split()
        if not all(one in found for one in wanted):
            continue
        cells = []
        for part in PARTS:
            allowed = [one for one in wanted if one != "en"]
            each = []
            for name in wanted:
                answers = as_model(found[name], part, allowed)["en" in wanted]
                each.append(100 * answers.count(name) / len(answers))
            cells.append(f"{numpy.mean(each):.0f} ({', '.join(f'{one:.0f}' for one in each)})")
        rows.append([choice, *cells])
    table(["Allowed", *PARTS.values()], rows)
    print("### The same from the engine, all 22 allowed: right / wrong / not named, out of 100\n")
    rows = []
    for name, about in found.items():
        cells = []
        for part in QUIET:
            names = [row[f"free_{part}"][0] for row in about["rows"]]
            hit, none = names.count(name), names.count("")
            cells.append(" / ".join(f"{100 * one / len(names):.0f}" for one in (hit, len(names) - hit - none, none)))
        rows.append([name, *cells])
    table(["Spoken", *QUIET.values()], rows)


def examples(found):
    print("## What it heard\n")
    for name, about in found.items():
        for row in about["rows"][:3]:
            print(f"- {name}, wanted: {row['wanted']}")
            for model in ("multi_quiet", "small_quiet", "free_whole_quiet"):
                if model in row:
                    print(f"  - {model}: {' | '.join(row[model])}")
            if name == "en":
                print(f"  - as Hindi and as Tamil: {' | '.join(row['inside_whole_quiet'])}")
    print()


def main():
    found = load(pathlib.Path(sys.argv[1]))
    errors(found)
    languages(found)
    rows = [json.loads(line) for line in open(sys.argv[2], encoding="utf-8")] if len(sys.argv) > 2 else []
    if rows:
        print("## Time and memory\n\nSeconds until the text is there, best (median) of 5.\n")
        table(list(rows[0]), [row.values() for row in rows])
    examples(found)


if __name__ == "__main__":
    main()
