from typing import Any

from kotoscope_tools.bench_data.checks import check_dataset, validate_case, validate_term


def _term(**kw: Any) -> dict[str, Any]:
    row: dict[str, Any] = {
        "id": "term-k-1",
        "project": "k",
        "split": "test",
        "surface": "Pod",
        "readings": ["ぽっど"],
        "kind": None,
        "evidence": ["a.md:1: Podの"],
        "annotation": "derived",
    }
    row.update(kw)
    return row


def _case(**kw: Any) -> dict[str, Any]:
    row: dict[str, Any] = {
        "id": "c1",
        "category": "project_terms",
        "project": "k",
        "split": "test",
        "input": "ぽっどの",
        "left_context": None,
        "expected": ["Podの"],
        "annotation": "derived",
        "source": "x@1:a.md#L1",
    }
    row.update(kw)
    return row


def test_valid_rows_have_no_errors() -> None:
    assert validate_term(_term()) == []
    assert validate_case(_case()) == []


def test_term_errors() -> None:
    assert validate_term(_term(readings=["ポッド"]))
    assert validate_term(_term(readings=[]))
    assert validate_term(_term(annotation="human"))
    assert validate_term(_term(split="train"))
    assert validate_term(_term(kind="latin"))
    assert validate_term(_term(kind="identifier")) == []
    assert validate_term(_term(readings=["あ" * 41]))
    bad = _term()
    del bad["kind"]
    assert validate_term(bad)


def test_case_errors() -> None:
    assert validate_case(_case(input="ぽっどno"))
    assert validate_case(_case(expected=[]))
    assert validate_case(_case(expected=[""]))
    assert validate_case(_case(category="sales"))
    assert validate_case(_case(input="あ" * 121))
    assert validate_case(_case(input="せいねんしで、"), external=True) == []
    assert validate_case(_case(input="青年"), external=True)


def test_check_dataset_finds_duplicates_leaks_and_split_conflicts() -> None:
    terms = [_term(), _term(id="term-k-2", surface="Job", split="dev")]
    cases = [
        _case(),
        _case(id="c1"),
        _case(id="c3", split="dev", project="j", expected=["podの"]),
    ]
    errs = check_dataset(terms, cases)
    joined = "\n".join(errs)
    assert "duplicate id" in joined
    assert "leak" in joined
    assert "project k" in joined  # k appears in both splits


def test_check_expected_in_sources(tmp_path: Any) -> None:
    from kotoscope_tools.bench_data.checks import check_expected_in_sources

    root = tmp_path / "k-docs" / "docs"
    root.mkdir(parents=True)
    (root / "a.md").write_text("# 見出し\n\nまず、`Pod`の設定を変更する。\n", encoding="utf-8")
    lock = {"k-docs": {"repo": "o/k", "commit": "a" * 40, "role": "docs"}}
    ok = _case(
        source=f"o/k@{'a' * 12}:docs/a.md#L3", expected=["Podの設定を"], left_context="まず、"
    )
    bad = _case(id="c2", source=f"o/k@{'a' * 12}:docs/a.md#L3", expected=["Podの設定で"])
    wrong_commit = _case(id="c3", source="o/k@bbbbbbbbbbbb:docs/a.md#L3")
    errs = check_expected_in_sources([ok, bad, wrong_commit], lock, tmp_path)
    assert len(errs) == 2
    assert any("c2" in e for e in errs) and any("c3" in e for e in errs)
