"""Tests for kotoscope_tools.loanwords (common katakana words from the Mozc OSS dictionary)."""

from __future__ import annotations

import gzip
from pathlib import Path

import pytest

from kotoscope_tools.loanwords import build, common_katakana, main


def _dict(tmp_path: Path, rows: list[str]) -> Path:
    d = tmp_path / "dictionary_oss"
    d.mkdir()
    (d / "dictionary00.txt").write_text("\n".join(rows) + "\n", encoding="utf-8")
    return d


def test_keeps_frequent_katakana_only(tmp_path: Path) -> None:
    d = _dict(
        tmp_path,
        [
            "ふったー\t1\t1\t5000\tフッター",
            "ふったー\t1\t1\t9000\tフッター",  # min cost wins
            "れあ\t1\t1\t8000\tレア",  # too rare
            "かんじ\t1\t1\t3000\t漢字",  # not katakana
            "あ\t1\t1\t3000\tア",  # single character
            "ぽーたるさいと\t1\t1\t4000\tポータル・サイト",
            "broken line",
        ],
    )
    assert common_katakana(d, max_cost=7000) == ["フッター", "ポータル・サイト"]


def test_build_writes_sorted_gzip_with_header(tmp_path: Path) -> None:
    d = _dict(tmp_path, ["ふったー\t1\t1\t5000\tフッター", "あだぷたー\t1\t1\t4000\tアダプター"])
    out = tmp_path / "out.txt.gz"
    n = build(d, out, max_cost=7000, commit="abc123")
    assert n == 2
    text = gzip.decompress(out.read_bytes()).decode("utf-8")
    lines = text.splitlines()
    assert lines[0].startswith("# ")
    assert any("abc123" in line for line in lines if line.startswith("#"))
    assert [line for line in lines if not line.startswith("#")] == ["アダプター", "フッター"]
    # Deterministic output (gzip mtime fixed).
    out2 = tmp_path / "out2.txt.gz"
    build(d, out2, max_cost=7000, commit="abc123")
    assert out.read_bytes() == out2.read_bytes()


def test_missing_dictionary_is_an_error(tmp_path: Path) -> None:
    with pytest.raises(FileNotFoundError):
        common_katakana(tmp_path / "nope", max_cost=7000)


def test_cli(tmp_path: Path) -> None:
    d = _dict(tmp_path, ["ふったー\t1\t1\t5000\tフッター"])
    out = tmp_path / "o.txt.gz"
    assert main(["--dictionary-dir", str(d), "--output", str(out), "--commit", "x"]) == 0
    assert out.exists()
