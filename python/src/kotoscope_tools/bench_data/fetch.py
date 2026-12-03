"""Network step: pin commits with ``gh api`` and make shallow sparse clones.

Everything after this step (extraction, building, checking) runs offline from
``datasets/cache/`` plus the committed lock and annotation files.
"""

from __future__ import annotations

import json
import re
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import Any

from .config import RepoSource

Runner = Callable[[list[str]], str]
_SHA = re.compile(r"^[0-9a-f]{40}$")


def run(cmd: list[str]) -> str:
    return subprocess.run(cmd, check=True, capture_output=True, text=True).stdout


def resolve_commit(repo: str, ref: str, runner: Runner = run) -> str:
    """Return the current commit SHA of ``ref`` in ``repo`` via the GitHub API."""
    out = runner(["gh", "api", f"repos/{repo}/commits/{ref}", "--jq", ".sha"]).strip()
    if not _SHA.match(out):
        raise ValueError(f"could not resolve {repo}@{ref}: {out!r}")
    return out


def lock_entry(source: RepoSource, commit: str) -> dict[str, Any]:
    return {
        "name": source.name,
        "project": source.project,
        "role": source.role,
        "repo": source.repo,
        "repo_url": source.repo_url,
        "ref": source.ref,
        "commit": commit,
        "license": source.license,
        "license_note": source.license_note,
        "sparse_paths": list(source.sparse_paths),
    }


def write_lock(path: Path, entries: list[dict[str, Any]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    data = sorted(entries, key=lambda e: str(e["name"]))
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def read_lock(path: Path) -> dict[str, dict[str, Any]]:
    if not path.exists():
        return {}
    data = json.loads(path.read_text(encoding="utf-8"))
    return {str(e["name"]): e for e in data}


def clone_commands(source: RepoSource, commit: str, dest: Path) -> list[list[str]]:
    """Commands for a depth-1, blob-filtered, sparse checkout of exactly ``commit``."""
    git = ["git", "-C", str(dest)]
    cmds: list[list[str]] = [
        ["git", "init", "-q", str(dest)],
        [*git, "remote", "add", "origin", source.repo_url + ".git"],
    ]
    if source.sparse_paths:
        cmds.append([*git, "sparse-checkout", "set", "--cone", *source.sparse_paths])
    cmds.append([*git, "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", commit])
    cmds.append([*git, "checkout", "-q", "--detach", "FETCH_HEAD"])
    return cmds


def head_commit(dest: Path) -> str | None:
    if not (dest / ".git").exists():
        return None
    try:
        return run(["git", "-C", str(dest), "rev-parse", "HEAD"]).strip()
    except subprocess.CalledProcessError:
        return None


def ensure_clone(source: RepoSource, commit: str, cache: Path) -> Path:
    dest = cache / source.name
    if head_commit(dest) == commit:
        return dest
    if dest.exists():
        subprocess.run(["rm", "-rf", str(dest)], check=True)
    for cmd in clone_commands(source, commit, dest):
        subprocess.run(cmd, check=True)
    return dest


def pin_and_fetch(
    sources: list[RepoSource], lock_path: Path, cache: Path, refresh: bool = False
) -> dict[str, dict[str, Any]]:
    """Resolve (or reuse) pinned commits and clone the repositories that hold data."""
    lock = {} if refresh else read_lock(lock_path)
    entries: list[dict[str, Any]] = []
    for src in sources:
        old = lock.get(src.name)
        commit = str(old["commit"]) if old else resolve_commit(src.repo, src.ref)
        entries.append(lock_entry(src, commit))
        if src.role != "code":
            ensure_clone(src, commit, cache)
    write_lock(lock_path, entries)
    return read_lock(lock_path)
