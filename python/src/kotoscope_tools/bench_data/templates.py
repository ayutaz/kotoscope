"""Synthetic marketing / bizdev sentences from fixed templates.

No public, clearly licensed marketing or business-development text in Japanese was
found for v0, so these categories are SYNTHETIC: a hand-written template with one
slot ``{X}`` filled with a term surface taken verbatim from the project documents.
They are not human input logs and are marked ``"annotation": "synthetic-template"``.
"""

from __future__ import annotations

import hashlib
from dataclasses import dataclass
from typing import Any, Protocol

MARKETING: list[str] = [
    "{X}の導入事例を公開しました",
    "{X}に関する無料セミナーを開催します",
    "{X}の新機能を発表しました",
    "{X}を使った活用事例をご紹介します",
    "{X}の最新情報をお届けします",
    "{X}の導入で作業時間を短縮",
    "{X}の魅力を分かりやすく解説します",
    "{X}の特集記事を掲載しました",
    "{X}の資料を無料で配布しています",
    "{X}の利用者の声を紹介します",
    "{X}に対応した新しい料金プランを発表",
    "{X}の認知度を高める施策を検討",
    "{X}の広告を配信します",
    "{X}の記事を毎週更新しています",
    "{X}の展示会に出展します",
    "{X}の紹介動画を公開中です",
    "{X}の顧客満足度を調査しました",
    "{X}の体験会に参加しませんか",
    "{X}の製品ページを刷新しました",
    "{X}の申し込みを受け付けています",
]

BIZDEV: list[str] = [
    "{X}の導入について打ち合わせを設定します",
    "{X}の見積書を送付いたします",
    "{X}の契約条件を確認させてください",
    "{X}との業務提携を検討しています",
    "{X}の導入効果を試算しました",
    "{X}の提案書を作成しました",
    "{X}の商談を来週に設定しました",
    "{X}の利用規約を改定します",
    "{X}の導入可否を社内で検討中です",
    "{X}の費用対効果を報告します",
    "{X}の要件を整理してお送りします",
    "{X}に関するお問い合わせをいただきました",
    "{X}の運用体制を説明します",
    "{X}の価格交渉を進めています",
    "{X}の導入スケジュールを共有します",
    "{X}の発注手続きを完了しました",
    "{X}の支援範囲を明確にします",
    "{X}の評価版を手配いたします",
    "{X}の請求書を発行しました",
    "{X}の取引先候補を洗い出します",
]


class Reader(Protocol):
    def reading(self, text: str) -> str | None: ...


@dataclass(frozen=True)
class TermFill:
    project: str
    surface: str
    reading: str
    term_id: str


def _h(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def fill_templates(
    category: str,
    templates: list[str],
    terms: list[TermFill],
    split: str,
    reader: Reader,
    limit: int,
) -> list[dict[str, Any]]:
    """Each term is used once; templates are taken round-robin. Templates whose
    fixed text the two analyzers do not read identically are skipped."""
    valid: list[tuple[str, str, str, str, str]] = []
    for t in templates:
        pre, post = t.split("{X}")
        rp, rq = reader.reading(pre), reader.reading(post)
        if rp is not None and rq is not None:
            valid.append((t, pre, post, rp, rq))
    if not valid:
        return []
    ordered = sorted(terms, key=lambda x: _h(category + x.term_id))
    out: list[dict[str, Any]] = []
    for i, term in enumerate(ordered[:limit]):
        t, pre, post, rp, rq = valid[i % len(valid)]
        expected = pre + term.surface + post
        out.append(
            {
                "id": f"{category}-{_h(t + term.term_id)[:12]}",
                "category": category,
                "project": term.project,
                "split": split,
                "input": rp + term.reading + rq,
                "left_context": None,
                "expected": [expected],
                "annotation": "synthetic-template",
                "source": f"template:{category}:{t}|term:{term.term_id}",
            }
        )
    return out
