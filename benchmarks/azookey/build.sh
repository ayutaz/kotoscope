#!/usr/bin/env bash
# AzooKeyKanaKanjiConverter を固定コミットで取得し、CLI（anco / CliTool）をビルドする。
#
# - sudo は使わない。成果物は benchmarks/azookey/.cache/ に置く（.gitignore 済み）。
# - 固定コミットは PINNED_COMMIT に記録（`gh api repos/azooKey/AzooKeyKanaKanjiConverter/commits/main` で取得）。
# - 辞書（azooKey_dictionary_storage 等）はリポジトリの手順どおり git submodule で取得する。
#   サブモジュールのコミットは親リポジトリの gitlink で固定される。
#
# 使い方: benchmarks/azookey/build.sh [--force]
#   --force  既存のビルドがあっても swift build をやり直す
# 出力: 最後の行に anco バイナリの絶対パスを出す。
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMMIT="$(tr -d '[:space:]' < "$HERE/PINNED_COMMIT")"
REPO_URL="https://github.com/azooKey/AzooKeyKanaKanjiConverter.git"
CACHE="$HERE/.cache"
SRC="$CACHE/AzooKeyKanaKanjiConverter-$COMMIT"
BIN="$SRC/.build/release/CliTool"
FORCE=0
for arg in "$@"; do
  case "$arg" in
    --force) FORCE=1 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

command -v swift >/dev/null || { echo "swift が見つからない（Swift 6.1 以上が必要）" >&2; exit 1; }
command -v git >/dev/null || { echo "git が見つからない" >&2; exit 1; }
echo "swift: $(swift --version 2>&1 | head -1)" >&2

mkdir -p "$CACHE"

if [ ! -d "$SRC/.git" ]; then
  echo "clone: $REPO_URL @ $COMMIT (shallow)" >&2
  tmp="$SRC.partial"
  rm -rf "$tmp"
  git init -q "$tmp"
  git -C "$tmp" remote add origin "$REPO_URL"
  git -C "$tmp" fetch -q --depth 1 origin "$COMMIT"
  git -C "$tmp" -c advice.detachedHead=false checkout -q FETCH_HEAD
  git -C "$tmp" submodule update -q --init --recursive --depth 1
  mv "$tmp" "$SRC"
fi

actual="$(git -C "$SRC" rev-parse HEAD)"
if [ "$actual" != "$COMMIT" ]; then
  echo "checkout のコミットが固定値と違う: $actual != $COMMIT" >&2
  exit 1
fi

if [ "$FORCE" = 1 ] || [ ! -x "$BIN" ]; then
  echo "build: swift build -c release -Xcxx -xobjective-c++ --product CliTool" >&2
  start=$(date +%s)
  (cd "$SRC" && swift build -c release -Xcxx -xobjective-c++ --product CliTool >&2)
  end=$(date +%s)
  echo "build_seconds=$((end - start))" >&2
  echo "$((end - start))" > "$CACHE/last_build_seconds"
fi

# 安定したパスでも呼べるようにリンクを張る
ln -sf "$BIN" "$CACHE/anco"
echo "$COMMIT" > "$CACHE/anco.commit"
echo "$BIN"
