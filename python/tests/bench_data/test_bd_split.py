from typing import Any

from kotoscope_tools.bench_data.split import dedupe_and_unleak, item_split, project_splits


def test_project_splits_are_40_60_and_deterministic() -> None:
    names = [f"p{i}" for i in range(10)]
    s = project_splits(names)
    assert sorted(s.values()).count("dev") == 4
    assert project_splits(list(reversed(names))) == s


def test_item_split_is_stable() -> None:
    assert item_split("abc") == item_split("abc")
    assert {item_split(str(i)) for i in range(50)} == {"dev", "test"}


def _c(i: str, split: str, exp: str, inp: str = "x", cat: str = "engineer") -> dict[str, Any]:
    return {"id": i, "split": split, "expected": [exp], "input": inp, "category": cat}


def test_dedupe_drops_dev_copies_of_test_items_and_near_duplicates() -> None:
    cases = [
        _c("a", "test", "Podの設定を変更"),
        _c("b", "dev", "Podの設定を変更"),  # exact leak -> drop dev
        _c("c", "dev", "pod の設定を変更"),  # normalized leak -> drop dev
        _c("d", "dev", "Podの設定を変更す"),  # near duplicate -> drop dev
        _c("e", "dev", "まったく別の文です"),
        _c("f", "dev", "まったく別の文です"),  # duplicate within split
    ]
    kept, report = dedupe_and_unleak(cases)
    assert [c["id"] for c in kept] == ["a", "e"]
    assert report == {"duplicate": 1, "leak_exact": 2, "leak_near": 1}
