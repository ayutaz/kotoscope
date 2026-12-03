"""Network step: katakana Japanese labels of Wikidata items (CC0) by English label.

One SPARQL query per batch of 100 English labels, so a full build makes only about
ten requests. Results are stored in ``annotations/wikidata_readings.jsonl`` and
used offline afterwards.
"""

from __future__ import annotations

import json
import urllib.parse
import urllib.request
from collections.abc import Iterable, Iterator
from typing import Any

from .kana import is_katakana_word, katakana_reading

ENDPOINT = "https://query.wikidata.org/sparql"
USER_AGENT = "kotoscope-bench-builder/0.1 (dataset build script; offline-reproducible)"


def batches(items: list[str], n: int) -> Iterator[list[str]]:
    for i in range(0, len(items), n):
        yield items[i : i + n]


def _lit(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"@en'


def build_query(labels: Iterable[str]) -> str:
    values = " ".join(_lit(x) for x in labels)
    return (
        "SELECT ?en ?item ?ja WHERE {\n"
        f"  VALUES ?en {{ {values} }}\n"
        "  ?item rdfs:label ?en .\n"
        "  { ?item rdfs:label ?ja } UNION { ?item skos:altLabel ?ja }\n"
        '  FILTER(LANG(?ja) = "ja")\n'
        "}"
    )


def parse_bindings(resp: dict[str, Any]) -> dict[str, dict[str, list[str]]]:
    out: dict[str, dict[str, list[str]]] = {}
    for b in resp.get("results", {}).get("bindings", []):
        en = str(b["en"]["value"])
        ja = str(b["ja"]["value"])
        if not is_katakana_word(ja):
            continue
        qid = str(b["item"]["value"]).rsplit("/", 1)[-1]
        rec = out.setdefault(en, {"qids": [], "readings": []})
        if qid not in rec["qids"]:
            rec["qids"].append(qid)
        r = katakana_reading(ja)
        if r not in rec["readings"]:
            rec["readings"].append(r)
    return out


def query(labels: list[str], timeout: float = 60.0) -> dict[str, Any]:
    data = urllib.parse.urlencode({"query": build_query(labels), "format": "json"}).encode()
    req = urllib.request.Request(
        ENDPOINT,
        data=data,
        headers={"User-Agent": USER_AGENT, "Accept": "application/sparql-results+json"},
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        result: dict[str, Any] = json.loads(r.read().decode("utf-8"))
        return result


def fetch_readings(surfaces: list[str], batch: int = 100) -> dict[str, dict[str, list[str]]]:
    out: dict[str, dict[str, list[str]]] = {}
    for chunk in batches(sorted(set(surfaces)), batch):
        for en, rec in parse_bindings(query(chunk)).items():
            cur = out.setdefault(en, {"qids": [], "readings": []})
            for k in ("qids", "readings"):
                cur[k].extend(x for x in rec[k] if x not in cur[k])
    return out
