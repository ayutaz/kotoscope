"""Check that the release version is consistent across the workspace.

Usage::

    python -m kotoscope_tools.check_version [--root DIR] [--tag TAG]
        [--require-changelog] [--github-output PATH]

The root ``Cargo.toml``'s ``[workspace.package].version`` is the source of truth.

* It must be a valid SemVer 2.0 version (pre-releases such as ``1.0.0-rc.1`` allowed).
* Every ``crates/*/Cargo.toml`` must use ``version.workspace = true`` or the same value.
* Every ``[workspace.dependencies]`` entry with a ``path`` (an internal crate) must carry a
  ``version`` equal to the workspace version.
* With ``--tag`` (``refs/tags/`` is stripped) the tag must be exactly ``v<version>``.
* ``CHANGELOG.md`` at the root must have a ``## [<version>]`` / ``## <version>`` /
  ``## v<version>`` heading (optionally followed by e.g. `` - 2026-01-01``).  It is
  required with ``--tag`` or ``--require-changelog``; otherwise problems are warnings.

On success the version is printed to stdout and, with ``--github-output``, appended as
``version=<v>``.  Any error makes the exit code 1.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path
from typing import Any

from kotoscope_tools._gha import append_text, display_path, error, warning

SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)"
    r"(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?"
    r"(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$"
)
_TOML_LINE_RE = re.compile(r"at line (\d+)")
_HEADER_RE = re.compile(r"^\s*\[\s*([^\[\]]+?)\s*\]\s*(?:#.*)?$")


def is_semver(value: str) -> bool:
    """Return True if ``value`` is a SemVer 2.0 version (no leading ``v``)."""
    return bool(SEMVER_RE.match(value))


def _normalize_table(name: str) -> str:
    return ".".join(part.strip().strip('"') for part in name.split("."))


def find_key_line(text: str, table: str, key: str) -> int | None:
    """Return the 1-based line of ``key`` (dotted keys allowed) inside ``[table]``.

    Falls back to the ``[table.key]`` header line.  Returns None when not found.
    """
    key_re = re.compile(rf'^\s*(?:"{re.escape(key)}"|{re.escape(key)})\s*[.=]')
    current: str | None = None
    for lineno, line in enumerate(text.splitlines(), start=1):
        header = _HEADER_RE.match(line)
        if header:
            current = _normalize_table(header.group(1))
            if current == f"{table}.{key}":
                return lineno
            continue
        if current == table and key_re.match(line):
            return lineno
    return None


def find_table_line(text: str, table: str) -> int | None:
    """Return the 1-based line of the ``[table]`` header, or None."""
    for lineno, line in enumerate(text.splitlines(), start=1):
        header = _HEADER_RE.match(line)
        if header and _normalize_table(header.group(1)) == table:
            return lineno
    return None


class Checker:
    """Collects problems while checking one workspace."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.errors = 0

    def rel(self, path: Path) -> str:
        return display_path(path, self.root)

    def error(self, message: str, path: Path | None = None, line: int | None = None) -> None:
        self.errors += 1
        error(message, self.rel(path) if path is not None else None, line)

    def warning(self, message: str, path: Path | None = None, line: int | None = None) -> None:
        warning(message, self.rel(path) if path is not None else None, line)

    def load_toml(self, path: Path) -> tuple[dict[str, Any], str] | None:
        try:
            text = path.read_text(encoding="utf-8")
        except FileNotFoundError:
            self.error("file not found", path)
            return None
        except (OSError, UnicodeDecodeError) as exc:
            self.error(f"cannot read file: {exc}", path)
            return None
        try:
            return tomllib.loads(text), text
        except tomllib.TOMLDecodeError as exc:
            match = _TOML_LINE_RE.search(str(exc))
            line = int(match.group(1)) if match else None
            self.error(f"invalid TOML: {exc}", path, line)
            return None


def _table(data: dict[str, Any], *keys: str) -> dict[str, Any]:
    current: Any = data
    for key in keys:
        if not isinstance(current, dict):
            return {}
        current = current.get(key, {})
    return current if isinstance(current, dict) else {}


def _check_crates(checker: Checker, version: str) -> None:
    for manifest in sorted((checker.root / "crates").glob("*/Cargo.toml")):
        loaded = checker.load_toml(manifest)
        if loaded is None:
            continue
        data, text = loaded
        package = _table(data, "package")
        line = find_key_line(text, "package", "version")
        value = package.get("version")
        if isinstance(value, dict):
            if value.get("workspace") is not True:
                checker.error(
                    "[package].version must be `version.workspace = true` "
                    f"or {version!r}, got {value!r}",
                    manifest,
                    line,
                )
        elif isinstance(value, str):
            if value != version:
                checker.error(
                    f"[package].version is {value!r} but the workspace version is "
                    f"{version!r} (use `version.workspace = true`)",
                    manifest,
                    line,
                )
        else:
            checker.error(
                "[package].version is missing; set `version.workspace = true`",
                manifest,
                find_table_line(text, "package"),
            )


def _check_internal_deps(
    checker: Checker, manifest: Path, data: dict[str, Any], text: str, version: str
) -> None:
    deps = _table(data, "workspace", "dependencies")
    for name, spec in deps.items():
        if not isinstance(spec, dict) or "path" not in spec:
            continue
        line = find_key_line(text, "workspace.dependencies", name)
        dep_version = spec.get("version")
        if dep_version is None:
            checker.error(
                f"internal dependency {name!r} has no version (expected {version!r})",
                manifest,
                line,
            )
        elif dep_version != version:
            checker.error(
                f"internal dependency {name!r} has version {dep_version!r} "
                f"but the workspace version is {version!r}",
                manifest,
                line,
            )


def _check_tag(checker: Checker, tag: str, version: str) -> None:
    name = tag.removeprefix("refs/tags/")
    expected = f"v{version}"
    if name != expected:
        checker.error(f"tag {name!r} does not match workspace version (expected {expected!r})")


def changelog_has_entry(text: str, version: str) -> bool:
    """Return True if ``text`` has a level-2 heading for ``version``."""
    v = re.escape(version)
    pattern = re.compile(rf"^##[ \t]+(?:\[v?{v}\]|v?{v})(?:[ \t].*)?$", re.MULTILINE)
    return bool(pattern.search(text))


def _check_changelog(checker: Checker, version: str, required: bool) -> None:
    path = checker.root / "CHANGELOG.md"
    report = checker.error if required else checker.warning
    try:
        text = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        report("CHANGELOG.md not found", path)
        return
    except (OSError, UnicodeDecodeError) as exc:
        report(f"cannot read CHANGELOG.md: {exc}", path)
        return
    if not changelog_has_entry(text, version):
        report(f"no `## [{version}]` heading found in CHANGELOG.md", path)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python -m kotoscope_tools.check_version",
        description="Check that the release version is consistent across the workspace.",
    )
    parser.add_argument("--root", type=Path, default=Path.cwd(), help="repository root")
    parser.add_argument("--tag", help="release tag, e.g. v0.1.0 or refs/tags/v0.1.0")
    parser.add_argument(
        "--require-changelog",
        action="store_true",
        help="fail when CHANGELOG.md has no entry for the version",
    )
    parser.add_argument("--github-output", type=Path, help="append version=<v> to this file")
    return parser


def main(argv: list[str] | None = None) -> int:
    """Run the version consistency check; return the process exit code."""
    args = build_parser().parse_args(argv)
    root: Path = args.root
    checker = Checker(root)
    manifest = root / "Cargo.toml"

    loaded = checker.load_toml(manifest)
    if loaded is None:
        return 1
    data, text = loaded
    version = _table(data, "workspace", "package").get("version")
    if not isinstance(version, str):
        checker.error("[workspace.package].version is missing", manifest)
        return 1
    if not is_semver(version):
        checker.error(
            f"workspace version {version!r} is not a valid SemVer version",
            manifest,
            find_key_line(text, "workspace.package", "version"),
        )

    _check_crates(checker, version)
    _check_internal_deps(checker, manifest, data, text, version)
    if args.tag is not None:
        _check_tag(checker, args.tag, version)
    _check_changelog(checker, version, required=args.tag is not None or args.require_changelog)

    if checker.errors:
        print(f"{checker.errors} version error(s) found", file=sys.stderr)
        return 1
    print(version)
    if args.github_output is not None:
        append_text(args.github_output, f"version={version}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
