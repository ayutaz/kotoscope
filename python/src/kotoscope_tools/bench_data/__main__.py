"""CLI: ``python -m kotoscope_tools.bench_data <command>``.

Network:  ``fetch`` (pin commits with gh api, sparse clones), ``wikidata``.
Offline:  ``llm-request`` (list terms that need LLM readings), ``build``, ``check``.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from .analyze import analyze, llm_request_surfaces
from .build import build, load_jsonl
from .checks import check_dataset, check_expected_in_sources, validate_case, validate_term
from .config import PROJECTS, all_sources
from .fetch import pin_and_fetch, read_lock
from .wikidata import fetch_readings


def _root() -> Path:
    return Path(__file__).resolve().parents[4]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="bench_data")
    ap.add_argument("command", choices=["fetch", "wikidata", "llm-request", "build", "check"])
    ap.add_argument("--root", type=Path, default=_root())
    ap.add_argument("--refresh", action="store_true", help="fetch: re-resolve commits")
    ap.add_argument("--out", type=Path, help="llm-request: output TSV")
    a = ap.parse_args(argv)
    root: Path = a.root
    cache = root / "datasets" / "cache"
    v0 = root / "datasets" / "kotoscope-bench" / "v0"
    lock_path = v0 / "sources.lock.json"

    if a.command == "fetch":
        lock = pin_and_fetch(all_sources(), lock_path, cache, refresh=a.refresh)
        print(f"pinned {len(lock)} repositories -> {lock_path}")
    elif a.command in ("llm-request", "wikidata"):
        data = analyze(cache, PROJECTS)
        req = llm_request_surfaces(
            {k: v.selected for k, v in data.items()},
            {k: v.stats for k, v in data.items()},
            len(data),
        )
        if a.command == "llm-request":
            done = {r["surface"] for r in load_jsonl(v0 / "annotations" / "llm_readings.jsonl")}
            todo = [(s, k) for s, k in req if s not in done]
            out = a.out or (cache / "llm_request.tsv")
            out.write_text("".join(f"{s}\t{k}\n" for s, k in todo), encoding="utf-8")
            print(f"{len(todo)} of {len(req)} surfaces still need readings -> {out}")
        else:
            res = fetch_readings([s for s, k in req if k != "code"])
            path = v0 / "annotations" / "wikidata_readings.jsonl"
            path.write_text(
                "".join(
                    json.dumps({"surface": k, **res[k]}, ensure_ascii=False) + "\n"
                    for k in sorted(res)
                ),
                encoding="utf-8",
            )
            print(f"wikidata: {len(res)} surfaces with katakana labels -> {path}")
    elif a.command == "build":
        stats = build(root)
        print(json.dumps(stats, ensure_ascii=False, indent=1))
    else:
        terms = load_jsonl(v0 / "terms.jsonl")
        cases = load_jsonl(v0 / "conversion.jsonl")
        ext = load_jsonl(root / "datasets" / "external" / "ajimee-bench" / "conversion.jsonl")
        errs = [e for r in terms for e in validate_term(r)]
        errs += [e for c in cases for e in validate_case(c)]
        errs += [e for c in ext for e in validate_case(c, external=True)]
        errs += check_dataset(terms, cases)
        if cache.exists():
            errs += check_expected_in_sources(cases, read_lock(lock_path), cache)
        for e in errs[:100]:
            print(e, file=sys.stderr)
        print(
            f"check: {len(terms)} terms, {len(cases)} cases, {len(ext)} external, "
            f"{len(errs)} errors"
        )
        return 1 if errs else 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
