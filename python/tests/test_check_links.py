"""Tests for kotoscope_tools.check_links."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

from kotoscope_tools import check_links
from kotoscope_tools.check_links import (
    collect_anchors,
    extract_links,
    find_markdown_files,
    slugify,
)


def write(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


@pytest.fixture(autouse=True)
def _no_gha(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


# --- slugify / anchors -------------------------------------------------------------------


@pytest.mark.parametrize(
    ("heading", "expected"),
    [
        ("Hello World", "hello-world"),
        ("Getting Started!", "getting-started"),
        ("API (v2) & More", "api-v2--more"),
        ("snake_case and-dash", "snake_case-and-dash"),
        ("日本語の見出し", "日本語の見出し"),
        ("設計方針\uff08概要\uff09", "設計方針概要"),  # fullwidth parens dropped
        ("`code` heading", "code-heading"),
        ("**Bold** text", "bold-text"),
        ("[Link](http://x.example) here", "link-here"),
        ("  Trim  ", "trim"),
    ],
)
def test_slugify(heading: str, expected: str) -> None:
    assert slugify(heading) == expected


def test_collect_anchors_duplicates_and_html() -> None:
    text = (
        "# Intro\n"
        "## Intro\n"
        "## Intro ##\n"
        "Setext Title\n"
        "============\n"
        "Sub\n"
        "---\n"
        '<a name="custom-name"></a>\n'
        '<div id="custom-id"></div>\n'
        "```\n"
        "# not a heading\n"
        "```\n"
    )
    anchors = collect_anchors(text)
    assert {"intro", "intro-1", "intro-2", "setext-title", "sub"} <= anchors
    assert {"custom-name", "custom-id"} <= anchors
    assert "not-a-heading" not in anchors


# --- extraction --------------------------------------------------------------------------


def test_extract_links_kinds_and_lines() -> None:
    text = (
        "See [doc](a.md) and ![img](img/p.png).\n"
        "\n"
        "[ref]: ./b.md\n"
        '[t](<my file.md> "Title")\n'
        "[nested [brackets]](c.md 'single')\n"
    )
    links = extract_links(text)
    assert [(link.line, link.target) for link in links] == [
        (1, "a.md"),
        (1, "img/p.png"),
        (3, "./b.md"),
        (4, "my file.md"),
        (5, "c.md"),
    ]


def test_extract_links_ignores_code() -> None:
    text = (
        "```md\n"
        "[x](missing1.md)\n"
        "```\n"
        "~~~\n"
        "[x](missing2.md)\n"
        "~~~\n"
        "Inline `[x](missing3.md)` code and ``[y](missing4.md)`` too.\n"
        "[real](real.md)\n"
    )
    assert [link.target for link in extract_links(text)] == ["real.md"]


def test_extract_links_skips_footnotes_and_comment_hack() -> None:
    text = "[^1]: a footnote, not a link\n[//]: # (comment)\n"
    assert [link.target for link in extract_links(text)] == ["#"]


def test_extract_links_unclosed_fence_hides_rest() -> None:
    text = "[a](a.md)\n```\n[b](b.md)\n"
    assert [link.target for link in extract_links(text)] == ["a.md"]


def test_extract_links_fence_needs_matching_char() -> None:
    text = "````\n```\n[x](x.md)\n````\n[y](y.md)\n"
    assert [link.target for link in extract_links(text)] == ["y.md"]


# --- file discovery ----------------------------------------------------------------------


def test_find_markdown_files_excludes_dirs(tmp_path: Path) -> None:
    write(tmp_path / "README.md", "")
    write(tmp_path / "docs" / "a.md", "")
    write(tmp_path / "docs" / "notes.txt", "")
    for excluded in check_links.EXCLUDED_DIRS:
        write(tmp_path / excluded / "x.md", "")
    write(tmp_path / "crates" / "foo" / "target" / "y.md", "")
    found = [p.relative_to(tmp_path).as_posix() for p in find_markdown_files(tmp_path)]
    assert found == ["README.md", "docs/a.md"]


# --- main: success paths -----------------------------------------------------------------


def test_main_all_links_ok(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    write(tmp_path / "docs" / "guide.md", "# Guide\n\n## Install Steps\n\n### 日本語 見出し\n")
    write(tmp_path / "docs" / "img" / "logo.png", "png")
    write(tmp_path / "docs" / "my file.md", "# X\n")
    write(tmp_path / "LICENSE", "license")
    write(
        tmp_path / "README.md",
        "# Top\n\n"
        "[guide](docs/guide.md)\n"
        "[install](docs/guide.md#install-steps)\n"
        "[jp](docs/guide.md#日本語-見出し)\n"
        "[jp-encoded](docs/guide.md#%E6%97%A5%E6%9C%AC%E8%AA%9E-%E8%A6%8B%E5%87%BA%E3%81%97)\n"
        "![logo](docs/img/logo.png)\n"
        "[space](docs/my%20file.md)\n"
        "[angle](<docs/my file.md>)\n"
        "[abs](/LICENSE)\n"
        "[dir](docs/)\n"
        "[self](#top)\n"
        "[web](https://example.com/missing.md)\n"
        "[mail](mailto:someone@example.com)\n"
        "[proto](//cdn.example.com/x.js)\n"
        "[ref]: docs/guide.md#guide\n",
    )
    code = check_links.main(["--root", str(tmp_path)])
    out = capsys.readouterr()
    assert code == 0, out.err
    assert out.err == ""
    assert "3 files, 14 links checked, 0 broken" in out.out
    assert "0 broken" in out.out


def test_main_link_outside_root_is_ok_if_exists(tmp_path: Path) -> None:
    root = tmp_path / "repo"
    write(tmp_path / "outside.md", "# Outside\n")
    write(root / "README.md", "[o](../outside.md#outside)\n")
    assert check_links.main(["--root", str(root)]) == 0


def test_main_html_anchor_ok(tmp_path: Path) -> None:
    write(tmp_path / "a.md", '<a name="legacy"></a>\n<h2 id="html-id">X</h2>\n')
    write(tmp_path / "b.md", "[l](a.md#legacy) [h](a.md#html-id)\n")
    assert check_links.main(["--root", str(tmp_path)]) == 0


def test_main_anchor_on_non_markdown_not_checked(tmp_path: Path) -> None:
    write(tmp_path / "src" / "lib.rs", "fn main() {}\n")
    write(tmp_path / "a.md", "[code](src/lib.rs#L1)\n")
    assert check_links.main(["--root", str(tmp_path)]) == 0


def test_main_no_files(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert check_links.main(["--root", str(tmp_path)]) == 0
    assert "no markdown files found" in capsys.readouterr().out


# --- main: failure paths -----------------------------------------------------------------


def test_main_reports_all_broken_links(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    write(tmp_path / "docs" / "guide.md", "# Guide\n## Dup\n## Dup\n")
    write(
        tmp_path / "README.md",
        "# Readme\n"
        "[missing](docs/nope.md)\n"
        "[bad-anchor](docs/guide.md#nope)\n"
        "[dup-ok](docs/guide.md#dup-1)\n"
        "[dup-bad](docs/guide.md#dup-2)\n"
        "[self-bad](#missing-section)\n"
        "![img](img/none.png)\n"
        "[abs-bad](/nothing/here.md)\n"
        "[ref-bad]: ./gone.md\n",
    )
    code = check_links.main(["--root", str(tmp_path)])
    out = capsys.readouterr()
    assert code == 1
    err_lines = out.err.strip().splitlines()
    assert len(err_lines) == 7
    assert err_lines[0].startswith("README.md:2: ")
    assert "docs/nope.md" in err_lines[0]
    assert err_lines[1].startswith("README.md:3: ")
    assert "#nope" in err_lines[1]
    assert err_lines[2].startswith("README.md:5: ")
    assert err_lines[3].startswith("README.md:6: ")
    assert err_lines[4].startswith("README.md:7: ")
    assert err_lines[5].startswith("README.md:8: ")
    assert err_lines[6].startswith("README.md:9: ")
    assert "7 broken" in out.out


def test_main_github_annotations(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    write(tmp_path / "a.md", "text\n[x](missing.md)\n")
    assert check_links.main(["--root", str(tmp_path)]) == 1
    err = capsys.readouterr().err
    assert "a.md:2: " in err
    assert "::error file=a.md,line=2::" in err


def test_main_explicit_paths(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    write(tmp_path / "good.md", "[ok](good.md)\n")
    write(tmp_path / "bad.md", "[x](missing.md)\n")
    write(tmp_path / "sub" / "inner.md", "[x](nope.md)\n")
    assert check_links.main(["--root", str(tmp_path), str(tmp_path / "good.md")]) == 0
    assert check_links.main(["--root", str(tmp_path), str(tmp_path / "sub")]) == 1
    err = capsys.readouterr().err
    assert "sub/inner.md:1: " in err
    assert "bad.md" not in err


def test_main_missing_path_argument(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert check_links.main(["--root", str(tmp_path), str(tmp_path / "nope.md")]) == 1
    assert "nope.md" in capsys.readouterr().err


def test_main_invalid_utf8(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    (tmp_path / "bin.md").write_bytes(b"\xff\xfe[x](y.md)")
    assert check_links.main(["--root", str(tmp_path)]) == 1
    assert "bin.md" in capsys.readouterr().err


def test_module_runs_as_script(tmp_path: Path) -> None:
    write(tmp_path / "a.md", "[x](missing.md)\n")
    result = subprocess.run(
        [sys.executable, "-m", "kotoscope_tools.check_links", "--root", str(tmp_path)],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 1
    assert "a.md:1: " in result.stderr
