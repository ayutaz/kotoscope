"""Per-crate coverage targets for KotoScope CI.

Reads an LCOV file (``cargo llvm-cov --lcov``), aggregates line coverage per crate (any
source file under ``crates/<name>/`` relative to ``--root``), optionally adds the Python
tooling coverage from ``coverage json`` output as the pseudo-crate ``python``, and compares
each against its target.

Usage::

    python -m kotoscope_tools.coverage_gate --lcov lcov.info \\
        [--python-json coverage.json] [--baseline-lcov base.info] \\
        [--baseline-python-json base.json] [--mode warn|fail] \\
        [--threshold NAME=PCT ...] [--default-threshold PCT] [--max-drop PT] \\
        [--fail-on-drop] [--summary PATH] [--root DIR]

Exit codes: ``0`` OK (or only warnings), ``1`` target missed in ``fail`` mode or a drop
with ``--fail-on-drop``, ``2`` unreadable/invalid input or bad arguments.

The mode defaults to ``$KOTOSCOPE_COVERAGE_MODE`` and then ``warn``.  Drops against the
baseline are warnings only unless ``--fail-on-drop`` is given.  The Markdown report is
printed to stdout and appended to ``--summary`` (e.g. ``$GITHUB_STEP_SUMMARY``).
"""

from __future__ import annotations

import argparse
import json
import os
from dataclasses import dataclass
from pathlib import Path

from kotoscope_tools._gha import append_text, display_path, error, warning

PYTHON = "python"
CRATE_PREFIX = "kotoscope-"
MODE_ENV = "KOTOSCOPE_COVERAGE_MODE"
MODES = ("warn", "fail")

DEFAULT_TARGETS: dict[str, float] = {
    "kotoscope-core": 90.0,
    "kotoscope-dictionary": 95.0,
    "kotoscope-reading": 90.0,
    "kotoscope-security": 95.0,
    PYTHON: 80.0,
}
DEFAULT_THRESHOLD = 80.0
DEFAULT_MAX_DROP = 0.1
_EPS = 1e-9


class InputError(Exception):
    """An input file could not be read or parsed."""

    def __init__(self, message: str, path: Path, line: int | None = None) -> None:
        super().__init__(message)
        self.message = message
        self.path = path
        self.line = line


@dataclass(frozen=True)
class CoverageEntry:
    """Line coverage for one crate (or ``python``).

    ``covered``/``total`` may be ``None`` when only a percentage is known.
    """

    name: str
    covered: int | None
    total: int | None
    percent_override: float | None = None

    @property
    def percent(self) -> float | None:
        """Coverage in percent, or ``None`` when there are no lines (N/A)."""
        if self.percent_override is not None:
            return self.percent_override
        if self.total is None or self.covered is None or self.total == 0:
            return None
        return 100.0 * self.covered / self.total


def normalize_name(name: str) -> str:
    """Map short crate names (``core``) to full names (``kotoscope-core``)."""
    name = name.strip()
    if name == PYTHON or name.startswith(CRATE_PREFIX):
        return name
    return CRATE_PREFIX + name


def _crate_of(source: str, root: Path) -> str | None:
    path = Path(source)
    if not path.is_absolute():
        path = root / path
    try:
        rel = path.resolve().relative_to(root.resolve())
    except ValueError:
        return None
    parts = rel.parts
    for index, part in enumerate(parts):
        # crates/<name>/<something>
        if part == "crates" and index + 2 < len(parts):
            return parts[index + 1]
    return None


def _parse_int(value: str, path: Path, line_no: int) -> int:
    try:
        number = int(value.strip())
    except ValueError:
        raise InputError(f"invalid number {value.strip()!r} in LCOV", path, line_no) from None
    if number < 0:
        raise InputError(f"negative count {number} in LCOV", path, line_no)
    return number


def parse_lcov(path: Path, root: Path) -> dict[str, CoverageEntry]:
    """Aggregate an LCOV file into per-crate line coverage."""
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise InputError(f"cannot read LCOV file: {exc}", path) from None

    totals: dict[str, list[int]] = {}
    source: str | None = None
    lf: int | None = None
    lh: int | None = None
    hits: dict[int, int] = {}

    def flush() -> None:
        if source is None:
            return
        crate = _crate_of(source, root)
        if crate is None:
            return
        found = lf if lf is not None else len(hits)
        hit = lh if lh is not None else sum(1 for h in hits.values() if h > 0)
        acc = totals.setdefault(crate, [0, 0])
        acc[0] += hit
        acc[1] += found

    for line_no, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        if line.startswith("SF:"):
            flush()
            source, lf, lh, hits = line[3:], None, None, {}
        elif line == "end_of_record":
            flush()
            source, lf, lh, hits = None, None, None, {}
        elif source is None:
            continue
        elif line.startswith("LF:"):
            lf = _parse_int(line[3:], path, line_no)
        elif line.startswith("LH:"):
            lh = _parse_int(line[3:], path, line_no)
        elif line.startswith("DA:"):
            fields = line[3:].split(",")
            if len(fields) < 2:
                raise InputError(f"malformed DA record {line!r}", path, line_no)
            number = _parse_int(fields[0], path, line_no)
            count = _parse_int(fields[1], path, line_no)
            hits[number] = max(hits.get(number, 0), count)
    flush()

    return {name: CoverageEntry(name, c, t) for name, (c, t) in totals.items()}


def parse_python_json(path: Path) -> CoverageEntry:
    """Read ``coverage json`` output into a ``python`` entry."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError) as exc:
        raise InputError(f"cannot read coverage JSON: {exc}", path) from None
    except json.JSONDecodeError as exc:
        raise InputError(f"invalid JSON: {exc.msg}", path, exc.lineno) from None
    totals = data.get("totals") if isinstance(data, dict) else None
    if not isinstance(totals, dict):
        raise InputError("coverage JSON has no 'totals' object", path)

    covered = totals.get("covered_lines")
    statements = totals.get("num_statements")
    covered_i = covered if isinstance(covered, int) and not isinstance(covered, bool) else None
    total_i = (
        statements if isinstance(statements, int) and not isinstance(statements, bool) else None
    )
    percent = totals.get("percent_covered")
    if isinstance(percent, int | float) and not isinstance(percent, bool):
        return CoverageEntry(PYTHON, covered_i, total_i, float(percent))
    if covered_i is not None and total_i is not None:
        return CoverageEntry(PYTHON, covered_i, total_i)
    raise InputError(
        "coverage JSON totals lack 'percent_covered' and 'covered_lines'/'num_statements'", path
    )


def _parse_pct(value: str, what: str) -> float:
    try:
        pct = float(value)
    except ValueError:
        raise ValueError(f"{what}: {value!r} is not a number") from None
    if not 0.0 <= pct <= 100.0:
        raise ValueError(f"{what}: {value!r} must be between 0 and 100")
    return pct


def _fmt_pct(value: float | None) -> str:
    return "N/A" if value is None else f"{value:.2f}%"


def _fmt_target(value: float) -> str:
    return f"{value:g}%"


def _fmt_lines(entry: CoverageEntry) -> str:
    if entry.covered is None or entry.total is None:
        return "-"
    return f"{entry.covered}/{entry.total}"


def _fmt_delta(value: float | None) -> str:
    return "-" if value is None else f"{value:+.2f}pt"


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.coverage_gate",
        description="Check per-crate line coverage against targets.",
    )
    parser.add_argument("--lcov", required=True, type=Path, help="LCOV file (cargo llvm-cov)")
    parser.add_argument("--python-json", type=Path, help="coverage.py JSON report")
    parser.add_argument("--baseline-lcov", type=Path, help="LCOV file of the base branch")
    parser.add_argument("--baseline-python-json", type=Path, help="coverage JSON of the base")
    parser.add_argument("--mode", choices=MODES, help=f"warn|fail (default: ${MODE_ENV}, warn)")
    parser.add_argument(
        "--threshold",
        action="append",
        default=[],
        metavar="NAME=PCT",
        help="override a target, e.g. core=90 or python=85 (repeatable)",
    )
    parser.add_argument(
        "--default-threshold",
        default=str(DEFAULT_THRESHOLD),
        metavar="PCT",
        help=f"target for crates without a specific one (default {DEFAULT_THRESHOLD:g})",
    )
    parser.add_argument(
        "--max-drop",
        type=float,
        default=DEFAULT_MAX_DROP,
        metavar="PT",
        help=f"drop (in points) tolerated vs. the baseline (default {DEFAULT_MAX_DROP:g})",
    )
    parser.add_argument("--fail-on-drop", action="store_true", help="exit 1 on coverage drops")
    parser.add_argument("--summary", type=Path, help="append the Markdown report to this file")
    parser.add_argument("--root", type=Path, default=Path.cwd(), help="repository root")
    return parser


def _report_input_error(exc: InputError, root: Path) -> None:
    error(exc.message, display_path(exc.path, root), exc.line)


def main(argv: list[str] | None = None) -> int:
    """CLI entry point; returns the process exit code."""
    args = _build_parser().parse_args(argv)
    root: Path = args.root.resolve()

    def resolve(p: Path) -> Path:
        return p if p.is_absolute() else Path.cwd() / p

    # --- configuration -------------------------------------------------------------
    mode: str | None = args.mode
    if mode is None:
        env_mode = os.environ.get(MODE_ENV, "").strip().lower()
        if env_mode and env_mode not in MODES:
            error(f"{MODE_ENV} must be 'warn' or 'fail', got {env_mode!r}")
            return 2
        mode = env_mode or "warn"

    targets = dict(DEFAULT_TARGETS)
    try:
        default_threshold = _parse_pct(args.default_threshold, "--default-threshold")
        for item in args.threshold:
            name, sep, value = item.partition("=")
            if not sep or not name.strip():
                raise ValueError(f"--threshold: expected NAME=PCT, got {item!r}")
            targets[normalize_name(name)] = _parse_pct(value.strip(), f"--threshold {name}")
    except ValueError as exc:
        error(str(exc))
        return 2
    if args.max_drop < 0:
        error("--max-drop must not be negative")
        return 2

    # --- inputs ----------------------------------------------------------------------
    try:
        current = parse_lcov(resolve(args.lcov), root)
        if args.python_json is not None:
            current[PYTHON] = parse_python_json(resolve(args.python_json))
    except InputError as exc:
        _report_input_error(exc, root)
        return 2

    baseline: dict[str, CoverageEntry] | None = None
    for option, path in (
        ("--baseline-lcov", args.baseline_lcov),
        ("--baseline-python-json", args.baseline_python_json),
    ):
        if path is None:
            continue
        full = resolve(path)
        if not full.is_file():
            warning(f"{option} file not found; skipping baseline comparison", display_path(full))
            continue
        try:
            if option == "--baseline-lcov":
                loaded = parse_lcov(full, root)
            else:
                loaded = {PYTHON: parse_python_json(full)}
        except InputError as exc:
            _report_input_error(exc, root)
            return 2
        baseline = {**(baseline or {}), **loaded}

    # --- evaluation ------------------------------------------------------------------
    names = sorted(n for n in current if n != PYTHON)
    if PYTHON in current:
        names.append(PYTHON)

    rows: list[str] = []
    below: list[str] = []
    drops: list[str] = []
    for name in names:
        entry = current[name]
        target = targets.get(name, default_threshold)
        pct = entry.percent
        if pct is None:
            status = "N/A"
        elif pct + _EPS >= target:
            status = "OK"
        else:
            status = "BELOW"
            below.append(f"- `{name}`: {_fmt_pct(pct)} < target {_fmt_target(target)}")

        delta: float | None = None
        base_entry = baseline.get(name) if baseline is not None else None
        base_pct = base_entry.percent if base_entry is not None else None
        if pct is not None and base_pct is not None:
            delta = round(pct - base_pct, 6) + 0.0
            if delta < -args.max_drop - _EPS:
                drops.append(
                    f"- `{name}`: {_fmt_pct(base_pct)} -> {_fmt_pct(pct)} ({_fmt_delta(delta)})"
                )
        rows.append(
            f"| {name} | {_fmt_lines(entry)} | {_fmt_pct(pct)} | {_fmt_target(target)} "
            f"| {status} | {_fmt_delta(delta)} |"
        )

    # --- report ----------------------------------------------------------------------
    lines = [
        "## Coverage",
        "",
        f"Mode: `{mode}`",
        "",
        "| Crate | Lines | Coverage | Target | Status | Δ vs base |",
        "| --- | ---: | ---: | ---: | --- | ---: |",
        *rows,
        "",
        "### Below target",
        "",
        *(below or ["None."]),
        "",
    ]
    if baseline is not None:
        lines += [
            f"### Coverage drops vs base (more than {args.max_drop:g}pt)",
            "",
            *(drops or ["None."]),
            "",
        ]
    if not names:
        lines.insert(4, "_No crate coverage data found._\n")
    report = "\n".join(lines)
    print(report)
    if args.summary is not None:
        append_text(resolve(args.summary), report)

    # --- diagnostics and exit code -------------------------------------------------
    lcov_display = display_path(resolve(args.lcov), root)
    for item in below:
        message = f"coverage below target: {item[2:]}"
        if mode == "fail":
            error(message, lcov_display)
        else:
            warning(message, lcov_display)
    for item in drops:
        message = f"coverage dropped vs base: {item[2:]}"
        if args.fail_on_drop:
            error(message, lcov_display)
        else:
            warning(message, lcov_display)

    if mode == "fail" and below:
        return 1
    if args.fail_on_drop and drops:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
