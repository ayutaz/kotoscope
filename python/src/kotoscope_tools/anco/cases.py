"""KotoScope-Bench の ``conversion.jsonl`` を、条件ごとの ``anco evaluate`` 入力 JSON にする。

条件 (:data:`CONDITIONS`):

- ``baseline``: ``user_dictionary`` を付けない (azooKey の標準辞書のみ)。
- ``kotoscope``: ケースの ``project`` と同じプロジェクトの KotoScope 辞書を付ける。
- ``oracle``: ケースの正解表記 (``expected``) だけを、ケースの読み (``input``) で登録した
  辞書を付ける。
- ``cross-project``: 明示した対応表 (``cross_project``) で選んだ、別プロジェクトの辞書を付ける。

プロジェクト間の情報分離のため、ケースと異なるプロジェクトの辞書を付けられるのは
``cross-project`` だけにしている。

anco の入力形式 (固定コミットの ``EvaluateCommand.swift``):
``[{"query", "answer": [str], "tag": [str], "left_context"?, "right_context"?,
"user_dictionary"?}]``。
``tag`` は Swift の Codable の都合で省略できない (省略すると ``keyNotFound`` で落ちる。実測)。
anco の出力には ``tag`` が残らないので、ケース ID との対応は :class:`ManifestEntry` で順番に取る。
"""

from __future__ import annotations

import json
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

from kotoscope_tools.anco.dictionary import UserDictItem, to_katakana

CONDITIONS: tuple[str, ...] = ("baseline", "kotoscope", "oracle", "cross-project")


class CaseFormatError(ValueError):
    """conversion.jsonl の形式が想定と違う。"""


class AncoInputError(ValueError):
    """条件と辞書の組み合わせが不正。"""


@dataclass(frozen=True)
class ConversionCase:
    id: str
    category: str | None
    project: str
    split: str | None
    input: str
    left_context: str | None
    expected: tuple[str, ...]


@dataclass(frozen=True)
class ManifestEntry:
    """anco 入力の i 番目の項目が、どのケースで、どの辞書を付けたか。"""

    id: str
    query: str
    dictionary_project: str | None
    dictionary_size: int

    def to_json(self) -> dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_json(cls, obj: Mapping[str, Any]) -> ManifestEntry:
        return cls(
            id=str(obj["id"]),
            query=str(obj["query"]),
            dictionary_project=obj.get("dictionary_project"),
            dictionary_size=int(obj.get("dictionary_size", 0)),
        )


@dataclass(frozen=True)
class EvaluateInput:
    condition: str
    items: list[dict[str, Any]]
    manifest: list[ManifestEntry]


def _opt_str(obj: Mapping[str, Any], key: str, lineno: int) -> str | None:
    value = obj.get(key)
    if value is not None and not isinstance(value, str):
        raise CaseFormatError(f"line {lineno}: '{key}' must be a string or null")
    return value


def _req_str(obj: Mapping[str, Any], key: str, lineno: int) -> str:
    value = obj.get(key)
    if not isinstance(value, str) or not value:
        raise CaseFormatError(f"line {lineno}: '{key}' is required (non-empty string)")
    return value


def parse_cases(lines: Iterable[str]) -> list[ConversionCase]:
    cases: list[ConversionCase] = []
    seen: set[str] = set()
    for lineno, raw in enumerate(lines, start=1):
        line = raw.strip()
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError as e:
            raise CaseFormatError(f"line {lineno}: invalid JSON: {e}") from e
        if not isinstance(obj, dict):
            raise CaseFormatError(f"line {lineno}: case must be a JSON object")
        expected = obj.get("expected")
        if (
            not isinstance(expected, list)
            or not expected
            or not all(isinstance(e, str) and e for e in expected)
        ):
            raise CaseFormatError(f"line {lineno}: 'expected' must be a non-empty list of strings")
        case = ConversionCase(
            id=_req_str(obj, "id", lineno),
            category=_opt_str(obj, "category", lineno),
            project=_req_str(obj, "project", lineno),
            split=_opt_str(obj, "split", lineno),
            input=_req_str(obj, "input", lineno),
            left_context=_opt_str(obj, "left_context", lineno),
            expected=tuple(expected),
        )
        if case.id in seen:
            raise CaseFormatError(f"line {lineno}: duplicate id {case.id!r}")
        seen.add(case.id)
        cases.append(case)
    return cases


def load_cases(path: Path, split: str | None = None) -> list[ConversionCase]:
    with path.open(encoding="utf-8") as f:
        cases = parse_cases(f)
    if split is not None:
        cases = [c for c in cases if c.split == split]
    return cases


def _select_dictionary(
    case: ConversionCase,
    condition: str,
    dictionaries: Mapping[str, Sequence[UserDictItem]],
    cross_project: Mapping[str, str] | None,
) -> tuple[str | None, Sequence[UserDictItem] | None]:
    if condition == "baseline":
        return None, None
    if condition == "oracle":
        reading = to_katakana(case.input)
        return f"oracle:{case.id}", [UserDictItem(word=e, reading=reading) for e in case.expected]
    if condition == "kotoscope":
        project = case.project
    else:  # cross-project
        assert cross_project is not None
        if case.project not in cross_project:
            raise AncoInputError(
                f"cross-project: no dictionary project chosen for project {case.project!r} "
                f"(case {case.id!r})"
            )
        project = cross_project[case.project]
        if project == case.project:
            raise AncoInputError(
                f"cross-project: project {case.project!r} is mapped to the same project"
            )
    if project not in dictionaries:
        raise AncoInputError(
            f"{condition}: no dictionary for project {project!r} (case {case.id!r})"
        )
    return project, dictionaries[project]


def build_evaluate_input(
    cases: Sequence[ConversionCase],
    condition: str,
    dictionaries: Mapping[str, Sequence[UserDictItem]] | None = None,
    *,
    cross_project: Mapping[str, str] | None = None,
) -> EvaluateInput:
    """条件 ``condition`` の anco evaluate 入力と、ケース ID との対応表を作る。

    ``dictionaries`` はプロジェクト名 → anco 辞書項目。``cross_project`` は
    ``cross-project`` 条件でだけ使う「ケースのプロジェクト → 付ける辞書のプロジェクト」の対応表。
    """
    if condition not in CONDITIONS:
        raise AncoInputError(f"unknown condition {condition!r} (choose from {CONDITIONS})")
    if condition == "cross-project" and cross_project is None:
        raise AncoInputError("cross-project: a project mapping (cross_project) is required")
    if condition != "cross-project" and cross_project is not None:
        raise AncoInputError(
            f"{condition}: cross_project mapping is only allowed for the cross-project condition"
        )
    dicts = dictionaries or {}
    items: list[dict[str, Any]] = []
    manifest: list[ManifestEntry] = []
    for case in cases:
        project, dictionary = _select_dictionary(case, condition, dicts, cross_project)
        item: dict[str, Any] = {
            "query": case.input,
            "answer": list(case.expected),
            "tag": [case.id],
        }
        if case.left_context is not None:
            item["left_context"] = case.left_context
        if dictionary is not None:
            item["user_dictionary"] = [d.to_json() for d in dictionary]
        items.append(item)
        manifest.append(
            ManifestEntry(
                id=case.id,
                query=case.input,
                dictionary_project=project,
                dictionary_size=len(dictionary) if dictionary is not None else 0,
            )
        )
    return EvaluateInput(condition=condition, items=items, manifest=manifest)
