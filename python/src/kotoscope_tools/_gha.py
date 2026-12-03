"""Shared diagnostics helpers for the CI tools.

Every problem is reported to stderr as ``path:line: message`` (or ``path: message`` when
there is no line).  When running inside GitHub Actions (``GITHUB_ACTIONS=true``) a workflow
command annotation (``::error file=...,line=...::msg``) is emitted as well, so the problem
shows up inline on the pull request.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path
from typing import Literal, TextIO

Level = Literal["error", "warning", "notice"]


def in_github_actions() -> bool:
    """Return True when running inside a GitHub Actions job."""
    return os.environ.get("GITHUB_ACTIONS", "").lower() == "true"


def _escape_data(value: str) -> str:
    return value.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def _escape_property(value: str) -> str:
    return _escape_data(value).replace(":", "%3A").replace(",", "%2C")


def format_location(path: str | Path | None, line: int | None = None) -> str:
    """Format ``path:line`` (or just ``path``) for plain-text diagnostics."""
    if path is None:
        return ""
    text = str(path)
    if line is not None:
        text += f":{line}"
    return text


def annotate(
    level: Level,
    message: str,
    path: str | Path | None = None,
    line: int | None = None,
    *,
    stream: TextIO | None = None,
) -> None:
    """Report a diagnostic to stderr, plus a GitHub annotation when in Actions."""
    out = stream if stream is not None else sys.stderr
    location = format_location(path, line)
    prefix = f"{location}: " if location else ""
    label = "" if level == "error" else f"{level}: "
    print(f"{prefix}{label}{message}", file=out)
    if in_github_actions():
        props: list[str] = []
        if path is not None:
            props.append(f"file={_escape_property(str(path))}")
        if line is not None:
            props.append(f"line={line}")
        joined = " " + ",".join(props) if props else ""
        print(f"::{level}{joined}::{_escape_data(message)}", file=out)


def error(message: str, path: str | Path | None = None, line: int | None = None) -> None:
    """Report an error (see :func:`annotate`)."""
    annotate("error", message, path, line)


def warning(message: str, path: str | Path | None = None, line: int | None = None) -> None:
    """Report a warning (see :func:`annotate`)."""
    annotate("warning", message, path, line)


def append_text(path: str | Path, text: str) -> None:
    """Append ``text`` to ``path`` (used for GITHUB_STEP_SUMMARY / GITHUB_OUTPUT)."""
    target = Path(path)
    if target.parent and not target.parent.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
    with target.open("a", encoding="utf-8") as fh:
        fh.write(text)
        if text and not text.endswith("\n"):
            fh.write("\n")


def display_path(path: Path, root: Path | None = None) -> str:
    """Return ``path`` relative to ``root`` (POSIX separators) when possible."""
    if root is not None:
        try:
            return path.resolve().relative_to(root.resolve()).as_posix()
        except ValueError:
            pass
    return path.as_posix()
