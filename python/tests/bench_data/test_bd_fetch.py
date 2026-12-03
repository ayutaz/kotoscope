from pathlib import Path

from kotoscope_tools.bench_data.config import MOZC, PROJECTS, all_sources
from kotoscope_tools.bench_data.fetch import (
    clone_commands,
    lock_entry,
    read_lock,
    resolve_commit,
    write_lock,
)


def test_all_sources_have_unique_names_and_known_roles() -> None:
    names = [s.name for s in all_sources()]
    assert len(names) == len(set(names))
    assert {s.role for s in all_sources()} <= {"docs", "code", "external"}
    assert 8 <= len(PROJECTS) <= 20


def test_resolve_commit_uses_gh_api() -> None:
    calls: list[list[str]] = []

    def runner(cmd: list[str]) -> str:
        calls.append(cmd)
        return "0123456789abcdef0123456789abcdef01234567\n"

    sha = resolve_commit("google/mozc", "master", runner)
    assert sha == "0123456789abcdef0123456789abcdef01234567"
    assert calls[0][:2] == ["gh", "api"]
    assert "repos/google/mozc/commits/master" in calls[0][2]


def test_resolve_commit_rejects_non_sha() -> None:
    def runner(cmd: list[str]) -> str:
        return "Not Found"

    try:
        resolve_commit("x/y", "main", runner)
    except ValueError:
        return
    raise AssertionError("expected ValueError")


def test_lock_roundtrip(tmp_path: Path) -> None:
    entry = lock_entry(MOZC, "a" * 40)
    assert entry["commit"] == "a" * 40
    assert entry["repo_url"] == "https://github.com/google/mozc"
    assert entry["sparse_paths"] == ["src/data/test/quality_regression_test"]
    path = tmp_path / "lock.json"
    write_lock(path, [entry])
    assert read_lock(path) == {"mozc-quality-regression": entry}


def test_clone_commands_are_shallow_and_sparse(tmp_path: Path) -> None:
    cmds = clone_commands(MOZC, "b" * 40, tmp_path / "mozc")
    flat = [" ".join(c) for c in cmds]
    assert any("sparse-checkout set" in c and "quality_regression_test" in c for c in flat)
    assert any("fetch" in c and "--depth" in c and "b" * 40 in c for c in flat)
    assert any("checkout" in c and "FETCH_HEAD" in c for c in flat)
