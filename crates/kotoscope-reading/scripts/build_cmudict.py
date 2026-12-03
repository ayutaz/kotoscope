#!/usr/bin/env python3
"""Build crates/kotoscope-reading/data/cmudict.tsv.gz from CMUdict.

Usage:
    curl -sSL -o /tmp/cmudict.dict \
      https://raw.githubusercontent.com/cmusphinx/cmudict/74790861f652b15e4ac49015a90074ad62a27690/cmudict.dict
    python3 -I scripts/build_cmudict.py /tmp/cmudict.dict data/cmudict.tsv.gz

Output format (UTF-8, gzip, sorted by word bytes, one word per line):
    word<TAB>PRON1[|PRON2]
where PRON is space separated ARPAbet with stress digits, e.g. `K L AO1 D`.
Only words made of [a-z] are kept, at most two pronunciations per word.
CMUdict is (C) Carnegie Mellon University, BSD-2-Clause style license (see NOTICE).
"""
import gzip
import re
import sys

WORD = re.compile(r"^[a-z]+$")


def main(src: str, dst: str) -> None:
    prons: dict[str, list[str]] = {}
    with open(src, encoding="utf-8") as f:
        for line in f:
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            head, _, pron = line.partition(" ")
            word = re.sub(r"\(\d+\)$", "", head)
            if not WORD.match(word):
                continue
            lst = prons.setdefault(word, [])
            if len(lst) < 2:
                lst.append(pron.strip())
    lines = [f"{w}\t{'|'.join(p)}\n" for w, p in sorted(prons.items(), key=lambda kv: kv[0].encode())]
    data = "".join(lines).encode("utf-8")
    # mtime=0 keeps the output reproducible.
    with open(dst, "wb") as out:
        with gzip.GzipFile(fileobj=out, mode="wb", compresslevel=9, mtime=0, filename="") as gz:
            gz.write(data)
    print(f"{len(lines)} words, {len(data)} bytes raw", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
