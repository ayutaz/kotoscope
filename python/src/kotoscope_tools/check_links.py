"""Offline broken-link checker for the repository's Markdown files.

Usage::

    python -m kotoscope_tools.check_links [--root DIR] [PATH ...]

Without PATH every ``**/*.md`` under ``--root`` (default: the current directory) is
checked, skipping tool/build directories such as ``.git``, ``target`` and ``.venv``.
A PATH that is a directory is searched the same way.

Checked link forms: inline links ``[text](url)``, images ``![alt](url)`` and reference
definitions ``[id]: url``.  Fenced code blocks (````` and ``~~~``) and inline code spans
are ignored.  URLs with a scheme (``https:``, ``mailto:`` ...) and protocol-relative URLs
are not checked, since the checker never touches the network.

Relative targets are resolved against the linking file, ``/``-prefixed ones against the
root; the target must exist (it may lie outside the root).  When the URL carries a
``#fragment`` and the target is a Markdown file, the fragment must match a heading slug
(GitHub style, duplicates get ``-1``, ``-2`` ...) or an HTML ``id``/``name`` attribute.
A bare ``#fragment`` refers to the linking file itself.

Every broken link is reported as ``path:line: message`` on stderr (plus a GitHub Actions
annotation when ``GITHUB_ACTIONS=true``); the exit status is 1 when any link is broken.
"""

from __future__ import annotations

import argparse
import os
import re
from collections.abc import Iterator, Sequence
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import unquote

from kotoscope_tools._gha import display_path, error

EXCLUDED_DIRS: frozenset[str] = frozenset(
    {
        ".git",
        "target",
        "node_modules",
        ".venv",
        ".build",
        ".mypy_cache",
        ".pytest_cache",
        ".ruff_cache",
    }
)
MARKDOWN_SUFFIXES: frozenset[str] = frozenset({".md", ".markdown"})

_FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
_INLINE_CODE_RE = re.compile(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)")
_URL_PART = r"(?:<[^<>\n]*>|[^\s()<>]*(?:\([^\s()]*\)[^\s()<>]*)*)"
_TITLE_PART = r"""(?:\s+(?:"[^"]*"|'[^']*'|\([^()]*\)))?"""
_INLINE_LINK_RE = re.compile(
    r"!?\[(?:[^\[\]\n]|\[[^\[\]\n]*\])*\]\(\s*(" + _URL_PART + r")" + _TITLE_PART + r"\s*\)"
)
_REF_DEF_RE = re.compile(r"^ {0,3}\[(?!\^)(?:[^\[\]\n]|\\.)+\]:\s*(<[^<>\n]*>|\S+)")
_SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.\-]*:")
_ATX_HEADING_RE = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$")
_SETEXT_UNDERLINE_RE = re.compile(r"^ {0,3}(=+|-+)[ \t]*$")
_HTML_ANCHOR_RE = re.compile(r"""\b(?:id|name)\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.IGNORECASE)
_MD_LINK_TEXT_RE = re.compile(r"!?\[([^\]]*)\]\([^)]*\)")
_HTML_TAG_RE = re.compile(r"<[^>]+>")
_SLUG_DROP_RE = re.compile(r"[^\w\- ]")


@dataclass(frozen=True)
class Link:
    """A link occurrence in a Markdown document."""

    line: int
    target: str


def _iter_code_free_lines(text: str) -> Iterator[tuple[int, str, str]]:
    """Yield ``(line_no, raw_line, line_without_inline_code)`` outside fenced blocks."""
    fence: str | None = None
    for line_no, raw in enumerate(text.splitlines(), start=1):
        match = _FENCE_RE.match(raw)
        if fence is not None:
            if (
                match
                and match.group(1)[0] == fence[0]
                and len(match.group(1)) >= len(fence)
                and not match.group(2).strip()
            ):
                fence = None
            continue
        if match and not (match.group(1)[0] == "`" and "`" in match.group(2)):
            fence = match.group(1)
            continue
        yield line_no, raw, _INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), raw)


def _clean_url(raw: str) -> str:
    raw = raw.strip()
    if raw.startswith("<") and raw.endswith(">"):
        raw = raw[1:-1].strip()
    return raw


def extract_links(text: str) -> list[Link]:
    """Return every inline link, image and reference definition outside code."""
    links: list[Link] = []
    for line_no, _raw, line in _iter_code_free_lines(text):
        ref = _REF_DEF_RE.match(line)
        if ref:
            links.append(Link(line_no, _clean_url(ref.group(1))))
            continue
        for match in _INLINE_LINK_RE.finditer(line):
            links.append(Link(line_no, _clean_url(match.group(1))))
    return links


def slugify(heading: str) -> str:
    """Return the GitHub-style anchor slug for a heading's text."""
    text = _MD_LINK_TEXT_RE.sub(r"\1", heading)
    text = _HTML_TAG_RE.sub("", text)
    text = text.replace("`", "").replace("*", "")
    text = text.strip().lower()
    text = _SLUG_DROP_RE.sub("", text)
    return text.replace(" ", "-")


def _heading_texts(text: str) -> Iterator[str]:
    previous: str | None = None
    for _line_no, raw, _line in _iter_code_free_lines(text):
        atx = _ATX_HEADING_RE.match(raw)
        if atx:
            yield atx.group(2) or ""
            previous = None
            continue
        # A "---" under a list item or blank line is a thematic break, not a heading.
        if (
            previous is not None
            and previous.strip()
            and _SETEXT_UNDERLINE_RE.match(raw)
            and not previous.lstrip().startswith(("-", "*", "+", ">"))
        ):
            yield previous.strip()
            previous = None
            continue
        previous = raw


def collect_anchors(text: str) -> set[str]:
    """Return all anchors a Markdown document defines (headings and HTML ids/names)."""
    anchors: set[str] = set()
    counts: dict[str, int] = {}
    for heading in _heading_texts(text):
        base = slugify(heading)
        seen = counts.get(base, 0)
        anchors.add(base if seen == 0 else f"{base}-{seen}")
        counts[base] = seen + 1
    for _line_no, _raw, line in _iter_code_free_lines(text):
        for match in _HTML_ANCHOR_RE.finditer(line):
            anchors.add(match.group(1) if match.group(1) is not None else match.group(2))
    return anchors


def _walk_markdown(base: Path) -> Iterator[Path]:
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = sorted(d for d in dirnames if d not in EXCLUDED_DIRS)
        for name in sorted(filenames):
            if Path(name).suffix.lower() in MARKDOWN_SUFFIXES:
                yield Path(dirpath) / name


def find_markdown_files(base: Path) -> list[Path]:
    """Return Markdown files under ``base`` (sorted), skipping excluded directories."""
    return sorted(_walk_markdown(base), key=lambda p: p.as_posix())


class _AnchorCache:
    def __init__(self) -> None:
        self._cache: dict[Path, set[str] | None] = {}

    def get(self, path: Path) -> set[str] | None:
        key = path.resolve()
        if key not in self._cache:
            try:
                self._cache[key] = collect_anchors(key.read_text(encoding="utf-8"))
            except (OSError, UnicodeDecodeError):
                self._cache[key] = None
        return self._cache[key]


def _check_link(source: Path, target: str, root: Path, anchors: _AnchorCache) -> str | None:
    """Return a problem description for ``target`` or None when the link is fine."""
    if not target or _SCHEME_RE.match(target) or target.startswith("//"):
        return None
    path_part, _, fragment = target.partition("#")
    path_part = unquote(path_part.split("?", 1)[0])
    fragment = unquote(fragment)
    if not path_part:
        resolved = source
    elif path_part.startswith("/"):
        resolved = root / path_part.lstrip("/")
    else:
        resolved = source.parent / path_part
    if not resolved.exists():
        return f"broken link '{target}': {path_part} does not exist"
    if fragment and resolved.is_file() and resolved.suffix.lower() in MARKDOWN_SUFFIXES:
        known = anchors.get(resolved)
        if known is None:
            return f"broken link '{target}': cannot read {path_part or source.name}"
        if fragment not in known and fragment.lower() not in known:
            where = path_part or "this file"
            return f"broken link '{target}': anchor #{fragment} not found in {where}"
    return None


def _resolve_inputs(paths: Sequence[str], root: Path) -> tuple[list[Path], list[str]]:
    files: list[Path] = []
    missing: list[str] = []
    for raw in paths:
        candidate = Path(raw)
        if not candidate.exists() and not candidate.is_absolute() and (root / raw).exists():
            candidate = root / raw
        if candidate.is_dir():
            files.extend(find_markdown_files(candidate))
        elif candidate.is_file():
            files.append(candidate)
        else:
            missing.append(raw)
    return files, missing


def _parse_args(argv: Sequence[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.check_links",
        description="Check Markdown files for broken relative links (offline).",
    )
    parser.add_argument("--root", default=".", help="repository root (default: cwd)")
    parser.add_argument("paths", nargs="*", metavar="PATH", help="files or directories")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    """Run the checker; return 0 when all links resolve, 1 otherwise."""
    args = _parse_args(argv)
    root = Path(args.root)
    if args.paths:
        files, missing = _resolve_inputs(args.paths, root)
    else:
        files, missing = find_markdown_files(root), []
    for raw in missing:
        error("path does not exist", raw)
    if not files and not missing:
        print("no markdown files found")
        return 0

    anchors = _AnchorCache()
    link_count = 0
    broken = 0
    unreadable = 0
    for path in files:
        shown = display_path(path, root)
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            error(f"cannot read file: {exc}", shown)
            unreadable += 1
            continue
        for link in extract_links(text):
            link_count += 1
            problem = _check_link(path, link.target, root, anchors)
            if problem is not None:
                error(problem, shown, link.line)
                broken += 1

    print(f"{len(files)} files, {link_count} links checked, {broken} broken")
    return 1 if broken or unreadable or missing else 0


if __name__ == "__main__":
    raise SystemExit(main())
