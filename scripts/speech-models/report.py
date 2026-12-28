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
PARTS = {"whole": "Whole recording", "3s": "First 3 s", "2s": "First 2 s", "3s_quiet": "3 s with 0.4 s and 1 s of quiet", "3s_little": "3 s with 0.1 s and 0.3 s of quiet"}
# What a person might switch on. English is not in the model, so it has to be noticed by nothing fitting well.
CHOICES = ["ta hi", "ta te", "hi mr", "hi pa", "bn as", "hi ur", "ta te ml kn", "ta hi en", "te hi en", "bn hi en", "mr hi en"]


def rate(rows, name):
    """Wrong words and letters per 100, and how far chance alone could move the words (95 of 100 draws)."""
    counts = {}
    for row in rows:
        found = mistakes(row["wanted"], row[name][1])
        counts.setdefault(row["sentence"], []).append(found)
    groups = [numpy.sum(group, axis=0) for group in counts.values()]
    total = numpy.sum(groups, axis=0)
    draw = random.Random(1)
    drawn = []
    for _ in range(1000):
        one = numpy.sum(draw.choices(groups, k=len(groups)), axis=0)
        drawn.append(100 * one[0] / one[1])
    low, high = numpy.quantile(drawn, [0.025, 0.975])
    return 100 * total[0] / total[1], (high - low) / 2, 100 * total[2] / total[3]


def table(head, rows):
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(str(cell) for cell in row) + " |")
    print()


def fits(rule, stored, allowed):
    """How well each allowed language fits one recording. The columns of the file are explained in measure.py."""
    nothing = stored[:, :1].astype("float64")
    best = stored[:, 1 : 1 + len(ALL)].astype("float64")[:, allowed]
    together = stored[:, 1 + len(ALL) :].astype("float64")[:, allowed]
    every = numpy.logaddexp(together, nothing)
    if rule == "surest":  # The best sign of each moment, "nothing" included.
        return (numpy.maximum(best, nothing) - every).mean(0)
    # Only moments in which at least one language hears something.
    busy = (best > nothing).any(1)
    if not busy.any():
        busy[:] = True
    if rule == "surest when busy":
        return (numpy.maximum(best, nothing) - every)[busy].mean(0)
    if rule == "best piece when busy":
        return (best - every)[busy].mean(0)
    if rule == "any piece when busy":
        return (together - every)[busy].mean(0)
    if rule == "share of all languages":
        return (together - numpy.logaddexp(numpy.logaddexp.reduce(together, axis=1, keepdims=True), nothing))[busy].mean(0)
    if rule == "loudest piece":
        return best[busy].mean(0)
    raise ValueError(rule)


RULES = ["surest", "surest when busy", "best piece when busy", "any piece when busy", "share of all languages", "loudest piece"]


def load(folder):
    found = {}
    for path in sorted(folder.rglob("heard.json")):
        about = json.loads(path.read_text(encoding="utf-8"))
        about["fits"] = {}
        for part in PARTS:
            with numpy.load(path.parent / f"fits-{part}.npz") as stored:
                about["fits"][part] = numpy.split(stored["table"], numpy.cumsum(stored["lengths"])[:-1])
        found[about["language"]] = about
    return found


def guess(rule, about, part, allowed):
    """The language and how well it fits, for each recording."""
    columns = [ALL.index(one) for one in allowed]
    values = numpy.array([fits(rule, stored, columns) for stored in about["fits"][part]])
    return [allowed[at] for at in values.argmax(1)], values.max(1)


def right(rule, found, part, allowed):
    spoken = [one for one in allowed if one in found]
    hits = [numpy.mean([one == name for one in guess(rule, found[name], part, allowed)[0]]) for name in spoken]
    return 100 * numpy.mean(hits)


def with_english(rule, found, part, allowed):
    """The limit below which it counts as English comes from every second recording. The others show how good it is."""
    names = [one for one in allowed if one != "en"]
    cases = [(name, *guess(rule, found[name], part, names)) for name in [*names, "en"]]

    def share(limit, start):
        hits = []
        for name, guesses, values in cases:
            taken = ["en" if value < limit else one for one, value in zip(guesses[start::2], values[start::2])]
            hits.append(numpy.mean([one == name for one in taken]))
        return 100 * numpy.mean(hits)

    limits = numpy.quantile(numpy.concatenate([values for *_, values in cases]), numpy.linspace(0, 1, 201))
    limit = max(limits, key=lambda one: share(one, 0))
    return share(limit, 1)


def read_once(rows):
    """Some speakers read their sentence two to four times, and the text has it once. That is no mistake of the model."""
    letters = [(len(plain(row["multi"][1]).replace(" ", "")), len(row["plain"].replace(" ", ""))) for row in rows]
    return [row for row, (heard, wanted) in zip(rows, letters) if heard <= 1.5 * wanted]


def errors(found):
    print("## Mistakes\n\nWrong words ± what chance can do / wrong letters, per 100.\n")
    rows, once, speeds = [], [], []
    for name, about in found.items():
        if name in ("en", "sd"):  # The model writes Sindhi in Devanagari, and the test texts are in Arabic letters.
            continue
        kept = read_once(about["rows"])
        for into, chosen in ((rows, about["rows"]), (once, kept)):
            cells = [name, len(chosen), len({row["sentence"] for row in chosen})]
            for model in ("multi", "multi_quiet", "small", "small_quiet", "exact"):
                if model in chosen[0]:
                    words, chance, letters = rate(chosen, model)
                    cells.append(f"{words:.1f} ± {chance:.1f} / {letters:.1f}")
                else:
                    cells.append("")
            into.append(cells)
    head = ["Language", "Recordings", "Sentences", "One for all", "with quiet", "Small", "with quiet", "One for all, weights as they were"]
    table(head, rows)
    print("Without recordings in which the sentence is read more than once:\n")
    table(head, once)
    print("Seconds of work for one second of speech, 4 threads:\n")
    for name, about in found.items():
        took = {model: about["took"][model] / about["seconds"] for model in ("multi", "small", "free_whole") if model in about["took"]}
        speeds.append([name, about["processor"], *(f"{took[model]:.3f}" if model in took else "" for model in ("free_whole", "small"))])
    table(["Language", "Processor", "One for all", "Small"], speeds)


def languages(found):
    spoken = [one for one in found if one != "en"]
    print("## Noticing the language\n\nRight out of 100, the mean of all languages. All 22 are allowed, or those with recordings.\n")
    table(
        ["Rule", *(f"{title}, {many}" for title in PARTS.values() for many in ("22", len(spoken)))],
        [[rule, *(f"{right(rule, found, part, many):.1f}" for part in PARTS for many in (ALL, spoken))] for rule in RULES],
    )
    best = RULES[0]  # The one in the model file, see fits() in encoder.py.
    for part, title in PARTS.items():
        print(f"### {title}: what is taken for what, rule “{best}”, all 22 allowed, out of 100\n")
        guesses = {name: guess(best, about, part, ALL)[0] for name, about in found.items()}
        columns = [one for one in ALL if any(one in taken for taken in guesses.values())]
        rows = []
        for name, taken in guesses.items():
            shares = [100 * taken.count(one) / len(taken) for one in columns]
            rows.append([name, *(f"{share:.0f}" if share else "" for share in shares)])
        table(["Spoken", *columns], rows)
    print("### Only a few languages allowed, right out of 100\n")
    rows = []
    for choice in CHOICES:
        allowed = choice.split()
        if not all(one in found for one in allowed):
            continue
        count = with_english if "en" in allowed else right
        rows.append([choice, *(f"{count(best, found, part, allowed):.1f}" for part in PARTS)])
    table(["Allowed", *PARTS.values()], rows)
    print("### The choice that the model file makes by itself, all 22 allowed, right out of 100\n")
    rows = [[name, *(f"{100 * numpy.mean([row[f'free_{part}'][0] == name for row in about['rows']]):.0f}" for part in PARTS)] for name, about in found.items()]
    table(["Spoken", *PARTS.values()], rows)


def examples(found):
    print("## What it heard\n")
    for name, about in found.items():
        for row in about["rows"][:3]:
            print(f"- {name}, wanted: {row['wanted']}")
            for model in ("multi", "small", "free_whole"):
                if model in row:
                    print(f"  - {model}: {' '.join(row[model])}")
            if name == "en":
                print(f"  - as Hindi and Tamil: {' / '.join(row['inside_whole'])}")
    print()


def main():
    found = load(pathlib.Path(sys.argv[1]))
    errors(found)
    languages(found)
    if len(sys.argv) > 2:
        print("## Time and memory\n")
        rows = [json.loads(line) for line in open(sys.argv[2], encoding="utf-8")]
        for row in rows:
            row.update({name: f"{value['best']} ({value['median']})" for name, value in row.items() if isinstance(value, dict)})
        table(list(rows[0]), [row.values() for row in rows])
    examples(found)


if __name__ == "__main__":
    main()
