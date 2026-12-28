"""Makes two texts comparable, and counts how many changes lead from one to the other."""

import re
import unicodedata

# Malayalam writes these letters in two ways that look the same: as one sign, or as a letter with two signs after it.
CHILLU = {"ണ": "ൺ", "ന": "ൻ", "ര": "ർ", "ല": "ൽ", "ള": "ൾ", "ക": "ൿ"}
# Digits and Latin letters: the model knows neither, so a sentence with them cannot be judged.
UNFAIR = re.compile(r"[0-9A-Za-z]|\d")


def plain(text):
    """One form for each letter, no punctuation, no signs that cannot be seen, one space between words."""
    text = unicodedata.normalize("NFC", text.lower())
    for letter, sign in CHILLU.items():
        text = text.replace(letter + "\u0d4d\u200d", sign)
    kept = []
    for sign in text:
        kind = unicodedata.category(sign)
        if kind == "Cf" or "\u064b" <= sign <= "\u0652":  # Joiners, and the short vowels that Urdu mostly leaves out.
            continue
        kept.append(" " if kind[0] in "PSZC" else sign)
    return " ".join("".join(kept).split())


def changes(wanted, heard):
    """How many parts have to be replaced, added or removed."""
    row = list(range(len(heard) + 1))
    for number, one in enumerate(wanted, 1):
        before, row[0] = row[0], number
        for at, other in enumerate(heard, 1):
            before, row[at] = row[at], min(row[at] + 1, row[at - 1] + 1, before + (one != other))
    return row[-1]


def mistakes(wanted, heard):
    """Wrong and all words, wrong and all letters. Spaces do not count as letters, so joined words are no mistake there."""
    wanted, heard = plain(wanted), plain(heard)
    words, letters = wanted.split(), wanted.replace(" ", "")
    return changes(words, heard.split()), len(words), changes(letters, heard.replace(" ", "")), len(letters)


if __name__ == "__main__":
    assert plain("  क़लम,\u200d  “Tea”।") == "क\u093cलम tea"
    assert plain("അവന്\u200d") == plain("അവൻ")
    assert mistakes("one two three", "one too") == (2, 3, 6, 11)
    assert mistakes("a b", "ab") == (2, 2, 0, 2)
    assert mistakes("a b", "") == (2, 2, 2, 2)
    assert UNFAIR.search("१९") and UNFAIR.search("usoc") and not UNFAIR.search("तीन")
    print("text.py works.")
