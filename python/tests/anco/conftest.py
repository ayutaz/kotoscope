"""anco 本体を使う結合テスト (``integration/``) の扱い。

- 既定の ``pytest`` では ``integration/`` を収集しない (skip ではなく収集対象から外す)。
- ``pytest -m anco`` と明示したときだけ収集する。そのとき anco がビルドされていなければ、
  黙って何もしないのではなく使い方の誤りとして止める (``benchmarks/azookey/build.sh`` を先に実行)。
"""

from __future__ import annotations

from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[3]
ANCO_CACHE = REPO_ROOT / "benchmarks" / "azookey" / ".cache"
INTEGRATION_DIR = Path(__file__).resolve().parent / "integration"


def anco_binary() -> Path | None:
    link = ANCO_CACHE / "anco"
    return link if link.exists() else None


def _anco_selected(config: pytest.Config) -> bool:
    markexpr: str = config.getoption("markexpr", default="") or ""
    return "anco" in markexpr and "not anco" not in markexpr


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line(
        "markers", "anco: needs the anco binary built by benchmarks/azookey/build.sh"
    )
    if _anco_selected(config) and anco_binary() is None:
        raise pytest.UsageError(
            f"-m anco was given but no anco binary at {ANCO_CACHE / 'anco'}; "
            "run benchmarks/azookey/build.sh first"
        )


def pytest_ignore_collect(collection_path: Path, config: pytest.Config) -> bool | None:
    in_integration = (
        collection_path == INTEGRATION_DIR or INTEGRATION_DIR in collection_path.parents
    )
    if in_integration and (not _anco_selected(config) or anco_binary() is None):
        return True
    return None
