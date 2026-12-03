"""Compare criterion benchmark results and flag large regressions only.

Usage::

    python -m kotoscope_tools.bench_compare --baseline DIR --current DIR \
        [--threshold-pct 30] [--summary PATH] [--fail]

``DIR`` is a criterion output directory (usually ``target/criterion``).  Every
``**/new/estimates.json`` below it is read; the benchmark ID is the path of the directory
containing ``new/``, relative to ``DIR``.  ``mean.point_estimate`` (nanoseconds) is compared
for benchmarks present in both directories.  Only slowdowns larger than ``+threshold%`` are
reported -- improvements and small fluctuations are ignored, since CI runners are noisy.

A Markdown report is printed to stdout and, with ``--summary``, appended to that file (for
``GITHUB_STEP_SUMMARY``).  Regressions are emitted as warning annotations; the exit code is
1 only when ``--fail`` is given and at least one regression was found.  A missing or empty
baseline (or current) directory means there is nothing to compare and exits with 0.
"""

from __future__ import annotations

import argparse
import json
import math
from dataclasses import dataclass, field
from pathlib import Path

from kotoscope_tools._gha import append_text, display_path, warning

DEFAULT_THRESHOLD_PCT = 30.0
HEADING = "## Benchmark comparison"


@dataclass(frozen=True)
class Regression:
    """A benchmark whose mean got slower than the threshold allows."""

    bench_id: str
    baseline_ns: float
    current_ns: float

    @property
    def change_pct(self) -> float:
        """Relative change of the mean, in percent (positive = slower)."""
        return (self.current_ns - self.baseline_ns) / self.baseline_ns * 100.0


@dataclass
class Comparison:
    """Result of comparing two sets of benchmark estimates."""

    threshold_pct: float
    compared: int = 0
    regressions: list[Regression] = field(default_factory=list)
    only_baseline: list[str] = field(default_factory=list)
    only_current: list[str] = field(default_factory=list)


def _read_mean(path: Path) -> float | None:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        value = data["mean"]["point_estimate"]
    except (OSError, UnicodeDecodeError, json.JSONDecodeError, KeyError, TypeError) as exc:
        warning(f"cannot read criterion estimate: {exc}", path)
        return None
    if isinstance(value, bool) or not isinstance(value, int | float) or not math.isfinite(value):
        warning(f"mean.point_estimate is not a finite number: {value!r}", path)
        return None
    return float(value)


def collect_estimates(directory: Path) -> dict[str, float]:
    """Return ``{bench_id: mean_ns}`` for every ``**/new/estimates.json`` under ``directory``."""
    if not directory.is_dir():
        return {}
    result: dict[str, float] = {}
    for path in sorted(directory.glob("**/new/estimates.json")):
        bench_dir = path.parent.parent
        bench_id = bench_dir.relative_to(directory).as_posix()
        if bench_id == ".":
            continue
        mean = _read_mean(path)
        if mean is not None:
            result[bench_id] = mean
    return result


def compare(
    baseline: dict[str, float], current: dict[str, float], threshold_pct: float
) -> Comparison:
    """Compare common benchmarks and collect those slower than ``+threshold_pct``."""
    result = Comparison(threshold_pct=threshold_pct)
    common = sorted(baseline.keys() & current.keys())
    result.compared = len(common)
    result.only_baseline = sorted(baseline.keys() - current.keys())
    result.only_current = sorted(current.keys() - baseline.keys())
    for bench_id in common:
        base, cur = baseline[bench_id], current[bench_id]
        if base <= 0:
            continue
        reg = Regression(bench_id, base, cur)
        if reg.change_pct > threshold_pct:
            result.regressions.append(reg)
    result.regressions.sort(key=lambda r: (-r.change_pct, r.bench_id))
    return result


def format_duration(ns: float) -> str:
    """Format a duration given in nanoseconds with a readable unit."""
    for unit, scale in (("s", 1e9), ("ms", 1e6), ("µs", 1e3)):
        if abs(ns) >= scale:
            return f"{ns / scale:.2f} {unit}"
    return f"{ns:.2f} ns"


def _plural(n: int, word: str) -> str:
    return f"{n} {word}" if n == 1 else f"{n} {word}s"


def render_markdown(result: Comparison) -> str:
    """Render the comparison as a Markdown section."""
    threshold = f"+{result.threshold_pct:g}%"
    lines = [
        HEADING,
        "",
        f"Compared {_plural(result.compared, 'benchmark')} (regression threshold {threshold}).",
        "",
    ]
    if result.regressions:
        lines += [
            f"### Regressions over {threshold}",
            "",
            "| Benchmark | Baseline | Current | Change |",
            "| --- | ---: | ---: | ---: |",
        ]
        lines += [
            f"| `{r.bench_id}` | {format_duration(r.baseline_ns)} | "
            f"{format_duration(r.current_ns)} | {r.change_pct:+.1f}% |"
            for r in result.regressions
        ]
    else:
        lines.append(f"No significant regressions (threshold {threshold}).")
    if result.only_baseline:
        lines += ["", f"Only in baseline (not compared): {len(result.only_baseline)}"]
    if result.only_current:
        lines += ["", f"Only in current (new, not compared): {len(result.only_current)}"]
    return "\n".join(lines) + "\n"


def render_nothing_to_compare(reason: str) -> str:
    """Render the Markdown section used when no comparison is possible."""
    return f"{HEADING}\n\n{reason}; nothing to compare.\n"


def _threshold(value: str) -> float:
    try:
        pct = float(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(f"not a number: {value!r}") from exc
    if not math.isfinite(pct) or pct < 0:
        raise argparse.ArgumentTypeError(f"threshold must be a non-negative number: {value!r}")
    return pct


def _parse_args(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.bench_compare",
        description="Report criterion benchmarks that regressed by more than a threshold.",
    )
    parser.add_argument("--baseline", type=Path, required=True, help="baseline criterion dir")
    parser.add_argument("--current", type=Path, required=True, help="current criterion dir")
    parser.add_argument(
        "--threshold-pct",
        type=_threshold,
        default=DEFAULT_THRESHOLD_PCT,
        help=f"slowdown (percent) treated as a regression (default {DEFAULT_THRESHOLD_PCT:g})",
    )
    parser.add_argument("--summary", type=Path, help="append the Markdown report to this file")
    parser.add_argument("--fail", action="store_true", help="exit 1 when regressions are found")
    return parser.parse_args(argv)


def _emit(markdown: str, summary: Path | None) -> None:
    print(markdown, end="")
    if summary is not None:
        append_text(summary, markdown)


def main(argv: list[str] | None = None) -> int:
    """Entry point; returns the process exit code."""
    args = _parse_args(argv)
    baseline = collect_estimates(args.baseline)
    if not baseline:
        _emit(render_nothing_to_compare("No baseline benchmark results found"), args.summary)
        return 0
    current = collect_estimates(args.current)
    if not current:
        warning("no current benchmark results found", display_path(args.current))
        _emit(render_nothing_to_compare("No current benchmark results found"), args.summary)
        return 0

    result = compare(baseline, current, args.threshold_pct)
    _emit(render_markdown(result), args.summary)
    for r in result.regressions:
        warning(
            f"benchmark {r.bench_id} regressed {r.change_pct:+.1f}% "
            f"({format_duration(r.baseline_ns)} -> {format_duration(r.current_ns)})"
        )
    if args.fail and result.regressions:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
