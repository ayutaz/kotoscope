"""KotoScope-Bench conversion.jsonl → anco evaluate 入力の変換のテスト。"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from kotoscope_tools.anco.cases import (
    CONDITIONS,
    AncoInputError,
    CaseFormatError,
    ConversionCase,
    build_evaluate_input,
    load_cases,
    parse_cases,
)
from kotoscope_tools.anco.dictionary import UserDictItem


def _case_line(**over: object) -> str:
    base: dict[str, object] = {
        "id": "c1",
        "category": "term",
        "project": "alpha",
        "split": "test",
        "input": "くばねてぃす",
        "left_context": None,
        "expected": ["Kubernetes"],
        "annotation": "",
        "source": "handmade",
    }
    base.update(over)
    return json.dumps(base, ensure_ascii=False)


def _case(
    cid: str,
    project: str,
    query: str = "あ",
    expected: tuple[str, ...] = ("亜",),
    left_context: str | None = None,
) -> ConversionCase:
    return ConversionCase(
        id=cid,
        category="term",
        project=project,
        split="test",
        input=query,
        left_context=left_context,
        expected=expected,
    )


DICTS = {
    "alpha": [UserDictItem("Alpha語", "アルファゴ")],
    "beta": [UserDictItem("Beta語", "ベータゴ")],
}


class TestParseCases:
    def test_parses_fields(self) -> None:
        [case] = parse_cases([_case_line(left_context="今日は")])
        assert case == ConversionCase(
            id="c1",
            category="term",
            project="alpha",
            split="test",
            input="くばねてぃす",
            left_context="今日は",
            expected=("Kubernetes",),
        )

    def test_blank_lines_ignored(self) -> None:
        assert len(parse_cases(["", _case_line(), " "])) == 1

    @pytest.mark.parametrize("missing", ["id", "project", "input", "expected"])
    def test_required_fields(self, missing: str) -> None:
        obj = json.loads(_case_line())
        del obj[missing]
        with pytest.raises(CaseFormatError, match=missing):
            parse_cases([json.dumps(obj)])

    def test_expected_must_be_non_empty_list_of_str(self) -> None:
        with pytest.raises(CaseFormatError, match="expected"):
            parse_cases([_case_line(expected=[])])
        with pytest.raises(CaseFormatError, match="expected"):
            parse_cases([_case_line(expected="Kubernetes")])

    def test_duplicate_ids_are_an_error(self) -> None:
        with pytest.raises(CaseFormatError, match="duplicate"):
            parse_cases([_case_line(), _case_line()])

    def test_load_with_split_filter(self, tmp_path: Path) -> None:
        path = tmp_path / "conversion.jsonl"
        path.write_text(
            "\n".join([_case_line(id="a", split="train"), _case_line(id="b", split="test")]),
            "utf-8",
        )
        assert [c.id for c in load_cases(path)] == ["a", "b"]
        assert [c.id for c in load_cases(path, split="test")] == ["b"]


class TestBuildEvaluateInput:
    def test_conditions_constant(self) -> None:
        assert CONDITIONS == ("baseline", "kotoscope", "oracle", "cross-project")

    def test_baseline_has_no_user_dictionary(self) -> None:
        out = build_evaluate_input([_case("c1", "alpha")], "baseline", DICTS)
        [item] = out.items
        assert "user_dictionary" not in item
        assert item["query"] == "あ"
        assert item["answer"] == ["亜"]
        assert item["tag"] == ["c1"]
        assert out.manifest[0].dictionary_project is None
        assert out.manifest[0].dictionary_size == 0

    def test_tag_is_always_present_because_anco_requires_it(self) -> None:
        out = build_evaluate_input([_case("c1", "alpha")], "baseline")
        assert "tag" in out.items[0]

    def test_left_context_is_passed_only_when_present(self) -> None:
        out = build_evaluate_input(
            [_case("c1", "alpha", left_context="前文"), _case("c2", "alpha")], "baseline"
        )
        assert out.items[0]["left_context"] == "前文"
        assert "left_context" not in out.items[1]

    def test_kotoscope_uses_dictionary_of_the_case_project(self) -> None:
        cases = [_case("c1", "alpha"), _case("c2", "beta")]
        out = build_evaluate_input(cases, "kotoscope", DICTS)
        assert out.items[0]["user_dictionary"] == [{"word": "Alpha語", "reading": "アルファゴ"}]
        assert out.items[1]["user_dictionary"] == [{"word": "Beta語", "reading": "ベータゴ"}]
        assert [m.dictionary_project for m in out.manifest] == ["alpha", "beta"]

    def test_kotoscope_without_dictionary_for_project_is_an_error(self) -> None:
        with pytest.raises(AncoInputError, match="gamma"):
            build_evaluate_input([_case("c1", "gamma")], "kotoscope", DICTS)

    def test_kotoscope_rejects_cross_project_mapping(self) -> None:
        with pytest.raises(AncoInputError, match="cross-project"):
            build_evaluate_input(
                [_case("c1", "alpha")], "kotoscope", DICTS, cross_project={"alpha": "beta"}
            )

    def test_oracle_contains_only_expected_surfaces_with_case_reading(self) -> None:
        case = _case("c1", "alpha", query="くばねてぃす", expected=("Kubernetes", "kubernetes"))
        out = build_evaluate_input([case], "oracle")
        assert out.items[0]["user_dictionary"] == [
            {"word": "Kubernetes", "reading": "クバネティス"},
            {"word": "kubernetes", "reading": "クバネティス"},
        ]
        assert out.manifest[0].dictionary_project == "oracle:c1"

    def test_cross_project_uses_explicit_other_project(self) -> None:
        cases = [_case("c1", "alpha"), _case("c2", "beta")]
        out = build_evaluate_input(
            cases, "cross-project", DICTS, cross_project={"alpha": "beta", "beta": "alpha"}
        )
        assert out.items[0]["user_dictionary"] == [{"word": "Beta語", "reading": "ベータゴ"}]
        assert out.items[1]["user_dictionary"] == [{"word": "Alpha語", "reading": "アルファゴ"}]
        assert [m.dictionary_project for m in out.manifest] == ["beta", "alpha"]

    def test_cross_project_requires_mapping_for_every_project(self) -> None:
        with pytest.raises(AncoInputError, match="beta"):
            build_evaluate_input(
                [_case("c1", "alpha"), _case("c2", "beta")],
                "cross-project",
                DICTS,
                cross_project={"alpha": "beta"},
            )

    def test_cross_project_must_differ_from_case_project(self) -> None:
        with pytest.raises(AncoInputError, match="same project"):
            build_evaluate_input(
                [_case("c1", "alpha")], "cross-project", DICTS, cross_project={"alpha": "alpha"}
            )

    def test_unknown_condition_is_an_error(self) -> None:
        with pytest.raises(AncoInputError, match="condition"):
            build_evaluate_input([_case("c1", "alpha")], "magic", DICTS)

    def test_manifest_keeps_ids_and_queries_in_order(self) -> None:
        cases = [_case("x", "alpha", query="い"), _case("y", "alpha", query="う")]
        out = build_evaluate_input(cases, "baseline")
        assert [(m.id, m.query) for m in out.manifest] == [("x", "い"), ("y", "う")]

    def test_items_are_json_serializable(self) -> None:
        out = build_evaluate_input([_case("c1", "alpha")], "kotoscope", DICTS)
        json.dumps(out.items, ensure_ascii=False)
