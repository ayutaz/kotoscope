from pathlib import Path

from kotoscope_tools.bench_data.config import RepoSource
from kotoscope_tools.bench_data.corpus import doc_files, load_sentences


def _src() -> RepoSource:
    return RepoSource(
        name="demo-docs",
        project="demo",
        role="docs",
        repo="o/demo",
        ref="main",
        license="MIT",
        license_note="",
        sparse_paths=("docs",),
        exclude_suffixes=(".en.md",),
    )


def test_doc_files_respects_paths_and_suffixes(tmp_path: Path) -> None:
    root = tmp_path / "demo-docs"
    (root / "docs" / "sub").mkdir(parents=True)
    (root / "docs" / "a.md").write_text("Podの説明です。", encoding="utf-8")
    (root / "docs" / "sub" / "b.mdx").write_text("Podを作る。", encoding="utf-8")
    (root / "docs" / "a.en.md").write_text("English", encoding="utf-8")
    (root / "docs" / "c.txt").write_text("無視", encoding="utf-8")
    (root / "README.md").write_text("外側", encoding="utf-8")
    files = doc_files(_src(), tmp_path)
    assert [f.relative_to(root).as_posix() for f in files] == ["docs/a.md", "docs/sub/b.mdx"]
    sents = load_sentences(_src(), tmp_path)
    assert [(s.path, s.text) for s in sents] == [
        ("docs/a.md", "Podの説明です。"),
        ("docs/sub/b.mdx", "Podを作る。"),
    ]
