"""Validate the line format of KotoScope dictionary TSV files.

Usage::

    python -m kotoscope_tools.validate_dictionaries [--root DIR] [PATH ...]

Without ``PATH`` every ``<root>/crates/*/data/**/*.tsv`` is checked (``--root`` defaults to
the current directory).  A ``PATH`` may also be a directory, in which case every ``*.tsv``
below it is checked.

Rules:

* The file is UTF-8 without a BOM.
* Empty lines and lines starting with ``#`` are ignored.
* If the first non-comment line's first column is ``reading`` it is a header row and
  its column count is the reference; otherwise the first data row is the reference.
* Each data row has at least two tab-separated columns and the same number of columns as the
  reference.
* Column 1 (reading) is non-empty and consists only of hiragana (U+3041-U+3096, U+309D-U+309E)
  and the prolonged sound mark ``ー`` (U+30FC).
* Column 2 (surface) is non-empty.
* No field has leading/trailing whitespace and no line ends with CR (CRLF line endings).

Format directive: a comment before the first data row of the form
``# 形式: surface<TAB>readings(comma)<TAB>kind<TAB>note`` (or ``# format: ...``; the separator
may be the literal ``<TAB>`` or a real tab) declares the column layout instead of the default
"reading, surface" order.  Then:

* The ``reading``/``readings`` column is checked by name.  ``readings`` or a ``(comma)`` suffix
  means comma-separated readings, each of which must be non-empty hiragana/``ー``.
* Trailing ``note``/``notes``/``comment`` columns are optional; all other columns are required.
* The ``surface`` column must be non-empty and unique within the file.

Every problem is reported as ``path:line: message`` on stderr (plus a GitHub annotation when
``GITHUB_ACTIONS=true``).  The exit code is 1 if any problem was found, otherwise 0.
"""

from __future__ import annotations

import argparse
import re
from collections.abc import Iterable, Sequence
from dataclasses import dataclass, field
from pathlib import Path

from kotoscope_tools import _gha

HEADER_FIRST_COLUMN = "reading"
DISCOVERY_PATTERN = "crates/*/data/**/*.tsv"
_BOM = b"\xef\xbb\xbf"
_DIRECTIVE_RE = re.compile(r"^#\s*(?:形式|format)\s*[:\uff1a]\s*(?P<spec>.+)$", re.IGNORECASE)
_SPLIT_RE = re.compile(r"<TAB>|\t", re.IGNORECASE)
_READING_NAMES = ("reading", "readings")
_OPTIONAL_NAMES = frozenset({"note", "notes", "comment"})


@dataclass(frozen=True)
class Problem:
    """One validation problem at a 1-based line number."""

    line: int
    message: str


@dataclass
class FileResult:
    """Validation result of a single file."""

    entries: int = 0
    errors: list[Problem] = field(default_factory=list)


@dataclass(frozen=True)
class Layout:
    """Column layout declared by a format directive."""

    names: tuple[str, ...]
    min_columns: int
    reading_index: int
    multi_reading: bool
    surface_index: int | None


def parse_directive(spec: str) -> Layout | str:
    """Parse the part after ``# 形式:``; return a :class:`Layout` or an error message."""
    raw_parts = [part.strip() for part in _SPLIT_RE.split(spec.strip())]
    names = tuple(re.sub(r"\(.*?\)", "", part).strip().lower() for part in raw_parts)
    reading_index = next((i for i, name in enumerate(names) if name in _READING_NAMES), None)
    if reading_index is None:
        return "format directive has no 'reading' or 'readings' column"
    multi = names[reading_index] == "readings" or "(comma)" in raw_parts[reading_index].lower()
    required = len(names)
    while required > 1 and names[required - 1] in _OPTIONAL_NAMES:
        required -= 1
    surface_index = names.index("surface") if "surface" in names else None
    return Layout(names, required, reading_index, multi, surface_index)


def is_reading_char(ch: str) -> bool:
    """Return True if ``ch`` may appear in a reading (hiragana or ``ー``)."""
    code = ord(ch)
    return 0x3041 <= code <= 0x3096 or 0x309D <= code <= 0x309E or code == 0x30FC


def _describe_chars(chars: Iterable[str]) -> str:
    return ", ".join(f"{ch!r} (U+{ord(ch):04X})" for ch in chars)


def _check_reading(reading: str, lineno: int, out: list[Problem]) -> None:
    bad = list(dict.fromkeys(ch for ch in reading if not is_reading_char(ch)))
    if bad:
        out.append(
            Problem(
                lineno,
                f"reading {reading!r} contains non-hiragana character(s): {_describe_chars(bad)}",
            )
        )


def _check_layout_row(
    fields: list[str],
    lineno: int,
    layout: Layout,
    surfaces: dict[str, int],
    out: list[Problem],
) -> None:
    for index, value in enumerate(fields, start=1):
        if value != value.strip():
            out.append(Problem(lineno, f"column {index} has leading or trailing whitespace"))
    low, high = layout.min_columns, len(layout.names)
    if not low <= len(fields) <= high:
        wanted = str(low) if low == high else f"{low}-{high}"
        out.append(Problem(lineno, f"expected {wanted} columns, got {len(fields)}"))
        if len(fields) < low:
            return
    reading = fields[layout.reading_index]
    if not reading:
        out.append(Problem(lineno, "reading is empty"))
    elif layout.multi_reading:
        for number, part in enumerate(reading.split(","), start=1):
            if not part:
                out.append(Problem(lineno, f"reading #{number} is empty"))
            else:
                _check_reading(part, lineno, out)
    else:
        _check_reading(reading, lineno, out)
    if layout.surface_index is not None:
        surface = fields[layout.surface_index]
        if not surface:
            out.append(Problem(lineno, "surface is empty"))
        elif surface in surfaces:
            out.append(
                Problem(
                    lineno,
                    f"duplicate surface {surface!r} (first seen on line {surfaces[surface]})",
                )
            )
        else:
            surfaces[surface] = lineno


def _check_row(fields: list[str], lineno: int, expected: int | None, out: list[Problem]) -> None:
    for index, value in enumerate(fields, start=1):
        if value != value.strip():
            out.append(Problem(lineno, f"column {index} has leading or trailing whitespace"))
    if len(fields) < 2:
        out.append(
            Problem(lineno, f"expected at least 2 columns (tab-separated), got {len(fields)}")
        )
        return
    if expected is not None and len(fields) != expected:
        out.append(Problem(lineno, f"expected {expected} columns, got {len(fields)}"))
    reading, surface = fields[0], fields[1]
    if not reading:
        out.append(Problem(lineno, "reading is empty"))
    else:
        _check_reading(reading, lineno, out)
    if not surface:
        out.append(Problem(lineno, "surface is empty"))


def validate_text(text: str) -> FileResult:
    """Validate decoded file contents (lines separated by ``\\n``)."""
    result = FileResult()
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    expected: int | None = None
    seen_first = False
    layout: Layout | None = None
    bad_directive = False
    surfaces: dict[str, int] = {}
    for lineno, raw in enumerate(lines, start=1):
        line = raw
        if line.endswith("\r"):
            result.errors.append(Problem(lineno, "line ends with CR (use LF line endings)"))
            line = line.rstrip("\r")
        if line.startswith("#"):
            match = _DIRECTIVE_RE.match(line)
            if match and not seen_first and layout is None and not bad_directive:
                parsed = parse_directive(match.group("spec"))
                if isinstance(parsed, str):
                    result.errors.append(Problem(lineno, parsed))
                    bad_directive = True
                else:
                    layout = parsed
            continue
        if line == "":
            continue
        if line.strip() == "":
            result.errors.append(Problem(lineno, "whitespace-only line"))
            continue
        fields = line.split("\t")
        if bad_directive:
            # The declared layout is unusable; do not guess, report the directive only.
            seen_first = True
            result.entries += 1
            continue
        if layout is not None:
            seen_first = True
            result.entries += 1
            _check_layout_row(fields, lineno, layout, surfaces, result.errors)
            continue
        if not seen_first:
            seen_first = True
            if fields[0] == HEADER_FIRST_COLUMN:
                expected = len(fields)
                continue
        result.entries += 1
        _check_row(fields, lineno, expected, result.errors)
        if expected is None and len(fields) >= 2:
            expected = len(fields)
    return result


def validate_file(path: Path) -> FileResult:
    """Read and validate one dictionary file."""
    data = path.read_bytes()
    problems: list[Problem] = []
    if data.startswith(_BOM):
        problems.append(Problem(1, "UTF-8 BOM is not allowed"))
        data = data[len(_BOM) :]
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as exc:
        lineno = data[: exc.start].count(b"\n") + 1
        problems.append(Problem(lineno, f"invalid UTF-8 byte sequence ({exc.reason})"))
        return FileResult(errors=problems)
    result = validate_text(text)
    result.errors[:0] = problems
    return result


def discover(root: Path) -> list[Path]:
    """Return the dictionary files under ``root/crates/*/data``."""
    return sorted(p for p in root.glob(DISCOVERY_PATTERN) if p.is_file())


def _expand(paths: Sequence[str], root: Path) -> tuple[list[Path], list[str]]:
    files: list[Path] = []
    missing: list[str] = []
    for raw in paths:
        candidate = Path(raw)
        if candidate.is_dir():
            files.extend(sorted(p for p in candidate.rglob("*.tsv") if p.is_file()))
        elif candidate.is_file():
            files.append(candidate)
        else:
            missing.append(raw)
    return files, missing


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.validate_dictionaries",
        description="Validate dictionary TSV files.",
    )
    parser.add_argument("--root", default=".", help="repository root (default: cwd)")
    parser.add_argument("paths", nargs="*", metavar="PATH", help="files or directories")
    return parser


def main(argv: list[str] | None = None) -> int:
    """Command-line entry point; returns the process exit code."""
    args = _build_parser().parse_args(argv)
    root = Path(args.root)
    error_count = 0
    if args.paths:
        files, missing = _expand(args.paths, root)
        for raw in missing:
            _gha.error("file or directory not found", raw)
            error_count += 1
    else:
        files = discover(root)
    if not files and error_count == 0:
        print("no dictionary files found")
        return 0

    entries = 0
    for path in files:
        shown = _gha.display_path(path, root)
        result = validate_file(path)
        entries += result.entries
        for problem in result.errors:
            _gha.error(problem.message, shown, problem.line)
        error_count += len(result.errors)

    print(f"{len(files)} files, {entries} entries checked, {error_count} error(s)")
    return 1 if error_count else 0


if __name__ == "__main__":
    raise SystemExit(main())
