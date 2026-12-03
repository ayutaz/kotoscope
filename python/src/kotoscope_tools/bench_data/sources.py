"""Conversion cases taken from existing, redistributable gold data.

* Mozc quality regression tests (BSD-3-Clause): only plain ``Conversion Expected``
  lines (the value must be the top candidate) whose key is pure hiragana.
* AJIMEE-Bench (CC BY-SA 3.0): converted to the KotoScope format but written to
  ``datasets/external/`` so that the share-alike licence stays separate.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any

from .kana import is_reading, kata_to_hira
from .split import item_split


def _h(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def mozc_cases(files: list[Path], repo: str, commit: str, root: Path) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for f in files:
        rel = f.relative_to(root).as_posix()
        for no, line in enumerate(f.read_text(encoding="utf-8").split("\n"), start=1):
            if not line or line.startswith("#"):
                continue
            cols = line.split("\t")
            if len(cols) < 4 or cols[3].strip() != "Conversion Expected":
                continue
            key, value = cols[1], cols[2]
            if not is_reading(key) or not value:
                continue
            cid = f"general-mozc-{_h(key + chr(9) + value)[:12]}"
            out.append(
                {
                    "id": cid,
                    "category": "general",
                    "project": None,
                    "split": item_split(cid),
                    "input": key,
                    "left_context": None,
                    "expected": [value],
                    "annotation": "source-gold",
                    "source": f"{repo}@{commit[:12]}:{rel}#L{no}",
                }
            )
    return out


def ajimee_cases(path: Path, repo: str, commit: str, root: Path) -> list[dict[str, Any]]:
    rel = path.relative_to(root).as_posix()
    out: list[dict[str, Any]] = []
    for item in json.loads(path.read_text(encoding="utf-8")):
        cid = f"general-ajimee-{item['index']}"
        ctx = item.get("context_text") or None
        out.append(
            {
                "id": cid,
                "category": "general",
                "project": None,
                "split": item_split(cid),
                "input": kata_to_hira(item["input"]),
                "left_context": ctx,
                "expected": list(item["expected_output"]),
                "annotation": "source-gold",
                "source": f"{repo}@{commit[:12]}:{rel}#index={item['index']}",
            }
        )
    return out
