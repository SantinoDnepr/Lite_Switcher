"""Merges the open Ukrainian word sources into one `word count` list for `dictgen literary`.

Usage: python -I tools/dict/uk_merge.py <folder with the downloaded files> <output.txt>

The sources (download URLs and licences are in docs/data-sources.md):
  uk_full.txt                          FrequencyWords 2018 (OpenSubtitles), CC BY-SA 4.0
  large_uk.msgpack.gz                  wordfreq (rspeer), CC BY-SA 4.0
  ukwiki-2022-08-30.txt                Ukrainian Wikipedia word counts (wikipedia-word-frequency), CC BY-SA 4.0
  sentence-collector.txt,
  ukrlib.com.ua-sampled-sentences.txt  Mozilla Common Voice sentences, CC0
  ukr_sentences.tsv.bz2                Tatoeba sentences, CC BY 2.0 FR
  kaikki-uk.jsonl                      English Wiktionary via kaikki.org (word forms), CC BY-SA 4.0

Every word is lower-cased, the stress mark is removed and the apostrophes ’ and ʼ become '. Only
words of the Ukrainian alphabet (an apostrophe only between letters) are kept.

The frequency of a word is the mean of its frequencies per million in the four frequency sources
(subtitles, wordfreq, Wikipedia, sentences), a source that does not have the word counting as zero:
a word known to several sources rises, the noise of one source sinks. The result is written as counts
on the scale of FrequencyWords, so `--min-count` of dictgen means what it meant for that list.
A form of Wiktionary that is found in the texts at least FORM_MIN_SEEN times is raised to FORM_COUNT:
it is a real form of the language, the texts only confirm that people use it.

The pack of 0.15.0 was built with:
  dictgen literary --code uk --name Ukrainian --freq uk_merged.txt --out LiteraryLanguages\\uk
    --license CC-BY-SA-4.0 --match uk --min-count 4 --unique "іїєґ" --forbidden "ьь" --apostrophe
    --sources "FrequencyWords-2018:uk,wordfreq:uk,ukwiki-2022-08-30,CommonVoice:uk,Tatoeba:ukr,Wiktionary-kaikki:uk"
"""

import bz2
import gzip
import json
import os
import re
import sys
from collections import Counter

ALPHABET = set("абвгґдеєжзиіїйклмнопрстуфхцчшщьюя")
APOSTROPHES = str.maketrans({"\u2019": "'", "\u02bc": "'", "`": "'"})
STRESS = "\u0301"
WORD = re.compile(r"[^\W\d_]+(?:['\u2019\u02bc][^\W\d_]+)*")
FORM_MIN_SEEN = 3
FORM_COUNT = 10


def normalize(word):
    w = word.lower().replace(STRESS, "").translate(APOSTROPHES)
    if not w or w[0] == "'" or w[-1] == "'" or "''" in w:
        return None
    if all(c in ALPHABET or c == "'" for c in w):
        return w
    return None


def read_counts(path):
    counts = Counter()
    with open(path, encoding="utf-8") as f:
        for line in f:
            parts = line.split()
            if len(parts) >= 2 and parts[1].isdigit():
                w = normalize(parts[0])
                if w:
                    counts[w] += int(parts[1])
    return counts


def read_wordfreq(path):
    import msgpack

    data = msgpack.unpackb(gzip.open(path).read(), raw=False)
    assert data[0].get("format") == "cB", data[0]
    freqs = Counter()
    for i, words in enumerate(data[1:]):
        f = 10 ** (-i / 100)
        for word in words:
            w = normalize(word)
            if w:
                freqs[w] += f
    return freqs  # fractions of all words


def count_sentences(lines, counts):
    for line in lines:
        for token in WORD.findall(line):
            w = normalize(token)
            if w:
                counts[w] += 1


def read_sentences(folder):
    counts = Counter()
    for name in ("sentence-collector.txt", "ukrlib.com.ua-sampled-sentences.txt"):
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            count_sentences(f, counts)
    with bz2.open(os.path.join(folder, "ukr_sentences.tsv.bz2"), "rt", encoding="utf-8") as f:
        count_sentences((line.split("\t", 2)[-1] for line in f), counts)
    return counts


def read_forms(path):
    forms = set()
    skip = {"romanization", "table-tags", "inflection-template", "class"}
    with open(path, encoding="utf-8") as f:
        for line in f:
            entry = json.loads(line)
            if entry.get("lang_code") not in (None, "uk"):
                continue
            words = [entry.get("word", "")]
            for form in entry.get("forms", []):
                if not skip.intersection(form.get("tags", [])):
                    words.append(form.get("form", ""))
            for word in words:
                w = normalize(word.strip()) if " " not in word.strip() else None
                if w:
                    forms.add(w)
    return forms


def per_million(counts):
    total = sum(counts.values())
    return {w: c * 1e6 / total for w, c in counts.items()}


def main(folder, out):
    subtitles = read_counts(os.path.join(folder, "uk_full.txt"))
    wiki = read_counts(os.path.join(folder, "ukwiki-2022-08-30.txt"))
    sentences = read_sentences(folder)
    wordfreq = {w: f * 1e6 for w, f in read_wordfreq(os.path.join(folder, "large_uk.msgpack.gz")).items()}
    forms = read_forms(os.path.join(folder, "kaikki-uk.jsonl"))

    sources = [per_million(subtitles), wordfreq, per_million(wiki), per_million(sentences)]
    scale = sum(subtitles.values()) / 1e6
    seen = Counter()
    for counts in (subtitles, wiki, sentences):
        seen.update(counts)

    merged = Counter()
    for w in set().union(*sources):
        merged[w] = round(sum(s.get(w, 0.0) for s in sources) / len(sources) * scale)
    raised = 0
    for w in forms:
        if seen[w] >= FORM_MIN_SEEN and merged[w] < FORM_COUNT:
            merged[w] = FORM_COUNT
            raised += 1

    with open(out, "w", encoding="utf-8", newline="\n") as f:
        for w, c in sorted(merged.items(), key=lambda x: (-x[1], x[0])):
            if c > 0:
                f.write(f"{w} {c}\n")
    print(
        f"subtitles {len(subtitles)}, wordfreq {len(wordfreq)}, wikipedia {len(wiki)}, sentences {len(sentences)}, "
        f"wiktionary forms {len(forms)} ({raised} raised); merged {sum(1 for c in merged.values() if c > 0)} words",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
