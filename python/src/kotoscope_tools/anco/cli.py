"""``python -m kotoscope_tools.anco`` のコマンドライン。

サブコマンド:

- ``convert-dict``: KotoScope 辞書 (JSONL) → anco の user_dictionary JSON
   (``anco evaluate`` の各項目にも、``anco session --config_user_dictionary`` にも使える形式)
- ``make-inputs``: conversion.jsonl → 条件ごとの ``<condition>.anco-input.json`` と
  ``<condition>.manifest.json`` (ケース ID と付けた辞書の記録)
- ``normalize``: anco evaluate の出力 + manifest → 正規化した候補リスト JSON
- ``summary``: 正規化 JSON の確認用集計 (Top-k、完全一致)
"""

from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from kotoscope_tools.anco.cases import (
    CONDITIONS,
    AncoInputError,
    CaseFormatError,
    ManifestEntry,
    build_evaluate_input,
    load_cases,
)
from kotoscope_tools.anco.dictionary import (
    DictionaryFormatError,
    UserDictItem,
    load_kotoscope_dictionary,
    to_anco_user_dictionary,
)
from kotoscope_tools.anco.results import AncoOutputError, normalize_results, summarize


def _key_value(text: str) -> tuple[str, str]:
    key, sep, value = text.partition("=")
    if not sep or not key or not value:
        raise argparse.ArgumentTypeError(f"expected KEY=VALUE, got {text!r}")
    return key, value


def _write_json(path: Path, obj: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", "utf-8")


def _load_anco_dictionary(path: Path, label: str) -> list[UserDictItem]:
    converted = to_anco_user_dictionary(load_kotoscope_dictionary(path))
    for s in converted.skipped:
        print(f"{label}: skipped {s.surface!r} reading {s.kana!r}: {s.reason}", file=sys.stderr)
    print(
        f"{label}: {len(converted.items)} items, {len(converted.skipped)} skipped readings",
        file=sys.stderr,
    )
    return converted.items


def _cmd_convert_dict(args: argparse.Namespace) -> int:
    items = _load_anco_dictionary(args.dictionary, str(args.dictionary))
    _write_json(args.out, [i.to_json() for i in items])
    return 0


def _cmd_make_inputs(args: argparse.Namespace) -> int:
    cases = load_cases(args.cases, split=args.split)
    dictionaries: dict[str, list[UserDictItem]] = {}
    for project, path in args.dict:
        if project in dictionaries:
            raise AncoInputError(f"--dict given twice for project {project!r}")
        dictionaries[project] = _load_anco_dictionary(Path(path), f"dict[{project}]")
    cross = dict(args.cross_project) if args.cross_project else None
    for condition in args.condition:
        built = build_evaluate_input(
            cases,
            condition,
            dictionaries,
            cross_project=cross if condition == "cross-project" else None,
        )
        _write_json(args.out_dir / f"{condition}.anco-input.json", built.items)
        _write_json(
            args.out_dir / f"{condition}.manifest.json",
            {
                "condition": condition,
                "cases": str(args.cases),
                "split": args.split,
                "entries": [m.to_json() for m in built.manifest],
            },
        )
        print(f"{condition}: {len(built.items)} items", file=sys.stderr)
    return 0


def _cmd_normalize(args: argparse.Namespace) -> int:
    manifest = json.loads(args.manifest.read_text("utf-8"))
    entries = [ManifestEntry.from_json(e) for e in manifest["entries"]]
    anco_output = json.loads(args.anco_output.read_text("utf-8"))
    normalized = normalize_results(
        anco_output, entries, commit=args.commit, condition=manifest["condition"]
    )
    _write_json(args.out, normalized)
    return 0


def _cmd_summary(args: argparse.Namespace) -> int:
    expected = {c.id: c.expected for c in load_cases(args.cases)}
    ks = tuple(args.k) if args.k else (1, 5)
    for path in args.results:
        s = summarize(json.loads(path.read_text("utf-8")), expected, ks=ks)
        cols = " ".join(f"top{k}={s[f'top{k}']}/{s['n']}" for k in ks)
        print(f"{s['condition']:<14} {cols}")
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.anco",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    sub = p.add_subparsers(dest="command", required=True)

    c = sub.add_parser("convert-dict", help="KotoScope dictionary JSONL -> anco user_dictionary")
    c.add_argument("dictionary", type=Path)
    c.add_argument("--out", type=Path, required=True)
    c.set_defaults(func=_cmd_convert_dict)

    m = sub.add_parser("make-inputs", help="conversion.jsonl -> anco evaluate inputs")
    m.add_argument("--cases", type=Path, required=True)
    m.add_argument("--split", default=None, help="use only cases of this split (e.g. test)")
    m.add_argument(
        "--dict",
        type=_key_value,
        action="append",
        default=[],
        metavar="PROJECT=PATH",
        help="KotoScope dictionary JSONL of a project",
    )
    m.add_argument("--condition", action="append", required=True, choices=CONDITIONS)
    m.add_argument(
        "--cross-project",
        type=_key_value,
        action="append",
        default=[],
        metavar="CASE_PROJECT=DICT_PROJECT",
        help="for cross-project: which other project's dictionary to attach",
    )
    m.add_argument("--out-dir", type=Path, required=True)
    m.set_defaults(func=_cmd_make_inputs)

    n = sub.add_parser("normalize", help="anco evaluate output -> normalized candidates JSON")
    n.add_argument("--anco-output", type=Path, required=True)
    n.add_argument("--manifest", type=Path, required=True)
    n.add_argument("--commit", required=True, help="full SHA of the anco build")
    n.add_argument("--out", type=Path, required=True)
    n.set_defaults(func=_cmd_normalize)

    s = sub.add_parser("summary", help="quick Top-k check of normalized results")
    s.add_argument("--cases", type=Path, required=True)
    s.add_argument("--k", type=int, action="append", default=[])
    s.add_argument("results", type=Path, nargs="+")
    s.set_defaults(func=_cmd_summary)
    return p


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        rc: int = args.func(args)
    except (DictionaryFormatError, CaseFormatError, AncoInputError, AncoOutputError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    return rc
