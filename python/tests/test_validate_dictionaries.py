"""Tests for kotoscope_tools.validate_dictionaries."""

from __future__ import annotations

from pathlib import Path

import pytest

from kotoscope_tools import validate_dictionaries as vd


@pytest.fixture(autouse=True)
def _no_gha(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


def write(path: Path, content: str | bytes) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(content, bytes):
        path.write_bytes(content)
    else:
        path.write_bytes(content.encode("utf-8"))
    return path


def run(tmp_path: Path, capsys: pytest.CaptureFixture[str], *args: str) -> tuple[int, str, str]:
    code = vd.main(["--root", str(tmp_path), *args])
    out, err = capsys.readouterr()
    return code, out, err


# --- validate_text (unit) ----------------------------------------------------


def test_valid_file_without_header() -> None:
    result = vd.validate_text("あい\t愛\nかんじ\t漢字\n")
    assert result.errors == []
    assert result.entries == 2


def test_header_row_is_allowed_and_sets_column_count() -> None:
    result = vd.validate_text("reading\tsurface\tpos\nあい\t愛\t名詞\n")
    assert result.errors == []
    assert result.entries == 1


def test_header_column_count_mismatch() -> None:
    result = vd.validate_text("reading\tsurface\tpos\nあい\t愛\n")
    assert [(e.line, "expected 3 columns") for e in result.errors] == [(2, "expected 3 columns")]
    assert "expected 3 columns, got 2" in result.errors[0].message


def test_comments_and_blank_lines_are_ignored() -> None:
    text = "# comment\n\n#another\nreading\tsurface\n\nあい\t愛\n# trailing\n"
    result = vd.validate_text(text)
    assert result.errors == []
    assert result.entries == 1


def test_header_only_detected_on_first_non_comment_line() -> None:
    result = vd.validate_text("あい\t愛\nreading\tsurface\n")
    assert len(result.errors) == 1
    assert result.errors[0].line == 2
    assert "reading" in result.errors[0].message


def test_too_few_columns() -> None:
    result = vd.validate_text("あい\n")
    assert len(result.errors) == 1
    assert result.errors[0].line == 1
    assert "at least 2 columns" in result.errors[0].message


def test_inconsistent_column_count_uses_first_data_row() -> None:
    result = vd.validate_text("あい\t愛\nかんじ\t漢字\t名詞\nうみ\t海\n")
    assert [e.line for e in result.errors] == [2]
    assert "expected 2 columns, got 3" in result.errors[0].message


def test_empty_reading() -> None:
    result = vd.validate_text("\t愛\n")
    assert len(result.errors) == 1
    assert "reading is empty" in result.errors[0].message


@pytest.mark.parametrize(
    "reading",
    ["アイ", "ai", "あい1", "愛", "あ い", "ゟ", "ヴ"],
)
def test_reading_with_invalid_characters(reading: str) -> None:
    result = vd.validate_text(f"{reading}\t表記\n")
    assert any("reading" in e.message for e in result.errors), result.errors


@pytest.mark.parametrize("reading", ["ぁ", "ゖ", "ゝゞ", "らーめん", "ゔぁ"])
def test_reading_boundary_characters_accepted(reading: str) -> None:
    assert vd.validate_text(f"{reading}\t表記\n").errors == []


def test_invalid_reading_message_names_character() -> None:
    result = vd.validate_text("あイ\t愛\n")
    assert "'イ'" in result.errors[0].message
    assert "U+30A4" in result.errors[0].message


def test_empty_surface() -> None:
    result = vd.validate_text("あい\t\n")
    assert len(result.errors) == 1
    assert "surface is empty" in result.errors[0].message


@pytest.mark.parametrize("line", [" あい\t愛", "あい \t愛", "あい\t愛 ", "あい\t　愛"])
def test_leading_or_trailing_whitespace(line: str) -> None:
    result = vd.validate_text(line + "\n")
    assert any("whitespace" in e.message for e in result.errors), result.errors


def test_whitespace_only_line_is_error() -> None:
    result = vd.validate_text("あい\t愛\n   \n")
    assert [e.line for e in result.errors] == [2]
    assert "whitespace" in result.errors[0].message


def test_crlf_is_error_on_every_line() -> None:
    result = vd.validate_text("あい\t愛\r\nうみ\t海\r\n")
    assert [e.line for e in result.errors] == [1, 2]
    assert all("CR" in e.message for e in result.errors)
    assert result.entries == 2


def test_all_errors_are_listed() -> None:
    text = "reading\tsurface\nアイ\t愛\nあい\t\nあい\n"
    result = vd.validate_text(text)
    assert [e.line for e in result.errors] == [2, 3, 4]


def test_no_trailing_newline_is_fine() -> None:
    result = vd.validate_text("あい\t愛")
    assert result.errors == []
    assert result.entries == 1


# --- validate_file -------------------------------------------------------------


def test_bom_is_error(tmp_path: Path) -> None:
    path = write(tmp_path / "a.tsv", b"\xef\xbb\xbf" + "あい\t愛\n".encode())
    result = vd.validate_file(path)
    assert len(result.errors) == 1
    assert result.errors[0].line == 1
    assert "BOM" in result.errors[0].message


def test_invalid_utf8_reports_line(tmp_path: Path) -> None:
    path = write(tmp_path / "a.tsv", "あい\t愛\n".encode() + b"\xff\xfe\t x\n")
    result = vd.validate_file(path)
    assert len(result.errors) == 1
    assert result.errors[0].line == 2
    assert "UTF-8" in result.errors[0].message


# --- main / CLI ----------------------------------------------------------------


def test_main_discovers_files_under_crates_data(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(tmp_path / "crates/kotoscope-dictionary/data/base.tsv", "あい\t愛\nうみ\t海\n")
    write(tmp_path / "crates/kotoscope-reading/data/sub/dir/x.tsv", "reading\tsurface\nか\t蚊\n")
    write(tmp_path / "crates/kotoscope-core/src/ignored.tsv", "BROKEN\n")
    write(tmp_path / "other/data/ignored.tsv", "BROKEN\n")
    code, out, err = run(tmp_path, capsys)
    assert code == 0, err
    assert "2 files, 3 entries checked" in out
    assert err == ""


def test_main_reports_errors_with_path_and_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(tmp_path / "crates/kotoscope-dictionary/data/bad.tsv", "あい\t愛\nアイ\t愛\n")
    code, out, err = run(tmp_path, capsys)
    assert code == 1
    assert "crates/kotoscope-dictionary/data/bad.tsv:2: " in err
    assert "1 error" in out
    assert "::error" not in err


def test_main_no_files_found(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    code, out, _ = run(tmp_path, capsys)
    assert code == 0
    assert "no dictionary files found" in out


def test_main_explicit_paths(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    good = write(tmp_path / "good.tsv", "あい\t愛\n")
    bad = write(tmp_path / "bad.tsv", "あい\n")
    code, out, err = run(tmp_path, capsys, str(good))
    assert code == 0
    assert "1 files, 1 entries checked" in out
    code, out, err = run(tmp_path, capsys, str(good), str(bad))
    assert code == 1
    assert "bad.tsv:1: " in err


def test_main_explicit_directory(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    write(tmp_path / "dicts/a.tsv", "あい\t愛\n")
    write(tmp_path / "dicts/nested/b.tsv", "うみ\t海\n")
    code, out, _ = run(tmp_path, capsys, str(tmp_path / "dicts"))
    assert code == 0
    assert "2 files, 2 entries checked" in out


def test_main_missing_path_is_error(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    code, _, err = run(tmp_path, capsys, str(tmp_path / "nope.tsv"))
    assert code == 1
    assert "nope.tsv" in err
    assert "not found" in err


def test_main_relative_paths_resolve_against_cwd(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    write(tmp_path / "crates/c/data/a.tsv", "あい\t愛\n")
    monkeypatch.chdir(tmp_path)
    assert vd.main([]) == 0
    assert "1 files, 1 entries checked" in capsys.readouterr().out
    assert vd.main(["crates/c/data/a.tsv"]) == 0


def test_main_emits_github_annotations(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    write(tmp_path / "crates/d/data/bad.tsv", "あい\t愛\nあい\n")
    code, _, err = run(tmp_path, capsys)
    assert code == 1
    assert "crates/d/data/bad.tsv:2: " in err
    assert "::error file=crates/d/data/bad.tsv,line=2::" in err


def test_module_has_docstring() -> None:
    assert vd.__doc__


# --- format directive (`# 形式: ...` / `# format: ...`) -----------------------------------

ROLE_HEADER = "# 形式: surface<TAB>readings(comma)<TAB>kind<TAB>note\n"


def test_format_directive_sets_column_layout() -> None:
    text = ROLE_HEADER + "Rust\tらすと\tproduct\n" + "CV\tしーぶい\tabbreviation\tコンバージョン\n"
    result = vd.validate_text(text)
    assert result.errors == []
    assert result.entries == 2


def test_format_directive_english_keyword_and_real_tabs() -> None:
    text = "# format: surface\treading\tkind\nRust\tらすと\tproduct\n"
    assert vd.validate_text(text).errors == []


def test_format_directive_trailing_note_is_optional_but_not_others() -> None:
    text = ROLE_HEADER + "Rust\tらすと\n"
    result = vd.validate_text(text)
    assert [p.message for p in result.errors] == ["expected 3-4 columns, got 2"]


def test_format_directive_too_many_columns() -> None:
    text = ROLE_HEADER + "Rust\tらすと\tproduct\tnote\textra\n"
    assert [p.message for p in vd.validate_text(text).errors] == ["expected 3-4 columns, got 5"]


def test_format_directive_checks_reading_column_by_name() -> None:
    text = ROLE_HEADER + "らすと\tRust\tproduct\n"
    messages = [p.message for p in vd.validate_text(text).errors]
    assert len(messages) == 1
    assert messages[0].startswith("reading 'Rust' contains non-hiragana")


def test_format_directive_comma_separated_readings() -> None:
    ok = ROLE_HEADER + "SQL\tえすきゅーえる,しーくぇる\ttechnical_term\n"
    assert vd.validate_text(ok).errors == []
    bad = ROLE_HEADER + "SQL\tえすきゅーえる,,シークェル\ttechnical_term\n"
    messages = [p.message for p in vd.validate_text(bad).errors]
    assert "reading #2 is empty" in messages
    assert any(m.startswith("reading 'シークェル' contains non-hiragana") for m in messages)


def test_format_directive_single_reading_column_rejects_comma() -> None:
    text = "# format: surface<TAB>reading\nSQL\tえす,しー\n"
    messages = [p.message for p in vd.validate_text(text).errors]
    assert len(messages) == 1
    assert "','" in messages[0]


def test_format_directive_empty_surface() -> None:
    text = ROLE_HEADER + "\tらすと\tproduct\n"
    assert "surface is empty" in [p.message for p in vd.validate_text(text).errors]


def test_format_directive_duplicate_surface() -> None:
    text = ROLE_HEADER + "Rust\tらすと\tproduct\nRust\tらすと\tproduct\n"
    messages = [(p.line, p.message) for p in vd.validate_text(text).errors]
    assert messages == [(3, "duplicate surface 'Rust' (first seen on line 2)")]


def test_format_directive_without_reading_column_is_error() -> None:
    text = "# format: surface<TAB>kind\nRust\tproduct\n"
    messages = [p.message for p in vd.validate_text(text).errors]
    assert messages == ["format directive has no 'reading' or 'readings' column"]


def test_format_directive_after_data_is_ignored() -> None:
    # Only directives before the first data row define the layout.
    text = "あ\t亜\n" + ROLE_HEADER + "い\t井\n"
    assert vd.validate_text(text).errors == []
