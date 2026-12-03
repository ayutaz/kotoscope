# ruff: noqa: RUF001
from kotoscope_tools.bench_data.terms import (
    Occurrence,
    TermStats,
    classify_kind,
    collect_stats,
    find_occurrences,
    paren_readings,
    select_terms,
)
from kotoscope_tools.bench_data.text import Sentence


def _s(text: str, spans: tuple[tuple[int, int], ...] = ()) -> Sentence:
    return Sentence("a.md", 3, text, spans)


def test_find_occurrences_katakana_latin_and_code() -> None:
    s = _s("useStateフックでPodのスケジューリングを行い、Server Componentsを使う。", ((0, 8),))
    occ = find_occurrences(s)
    got = {(o.surface, o.kind) for o in occ}
    assert ("useState", "code") in got
    assert ("Pod", "latin") in got
    assert ("スケジューリング", "katakana") in got
    assert ("Server Components", "latin") in got
    assert ("フック", "katakana") in got
    pod = next(o for o in occ if o.surface == "Pod")
    assert s.text[pod.start : pod.end] == "Pod"


def test_find_occurrences_skips_english_sentences_and_stopwords() -> None:
    s = _s("例: This is a very long English phrase と書く。")
    assert all(o.kind == "katakana" or o.surface != "This" for o in find_occurrences(s))
    assert not [o for o in find_occurrences(s) if o.kind != "katakana"]
    s2 = _s("the と a の違い。")
    assert not find_occurrences(s2)


def test_find_occurrences_short_katakana_and_numbers_are_skipped() -> None:
    s = _s("v1.2とキーとメモ123を見る。")
    assert {o.surface for o in find_occurrences(s)} == set()


def test_code_span_with_path_or_flag_is_skipped() -> None:
    s = _s("--forceとsrc/a/b/c.tsを指定する。", ((0, 7), (8, 20)))
    assert not [o for o in find_occurrences(s) if o.kind == "code"]


def test_classify_kind() -> None:
    assert classify_kind("API", in_code=False) == "acronym"
    assert classify_kind("HTTPS", in_code=False) == "acronym"
    assert classify_kind("Kubernetes", in_code=False) == "latin"
    assert classify_kind("kubectl", in_code=True) == "code"
    assert classify_kind("コンテナ", in_code=False) == "katakana"


def test_paren_readings() -> None:
    s = _s("Kubernetes（クバネティス）はPod (ポッド) とサービス（Service）を扱う。")
    got = {(r.surface, r.reading) for r in paren_readings(s)}
    assert ("Kubernetes", "くばねてぃす") in got
    assert ("Pod", "ぽっど") in got
    assert ("Service", "さーびす") in got


def test_paren_readings_reject_expansions() -> None:
    s = _s("API（アプリケーションプログラミングインターフェース）を使う。")
    assert not paren_readings(s)


def _occ(surface: str, kind: str, path: str) -> tuple[str, Occurrence]:
    return surface, Occurrence(surface, kind, 0, len(surface), Sentence(path, 1, surface, ()))


def test_collect_stats_and_select_terms_rules() -> None:
    per_project = {
        "p1": [_occ("Pod", "latin", f"f{i}.md")[1] for i in range(4)]
        + [_occ("ファイル", "katakana", f"f{i}.md")[1] for i in range(5)]
        + [_occ("レア", "katakana", "f1.md")[1]],
        "p2": [_occ("ファイル", "katakana", "g.md")[1] for _ in range(3)],
        "p3": [_occ("ファイル", "katakana", "h.md")[1] for _ in range(3)],
    }
    stats = collect_stats(per_project)
    assert stats["p1"]["Pod"].count == 4
    assert stats["p1"]["Pod"].files == 4
    assert stats["p1"]["Pod"].spread == 1
    assert stats["p1"]["ファイル"].spread == 3
    chosen = select_terms(stats["p1"], n_projects=3, max_per_kind=10)
    names = [t.surface for t in chosen]
    assert "Pod" in names
    assert "ファイル" not in names  # in more than half of the projects -> generic
    assert "レア" not in names  # too rare


def test_select_terms_cap_is_deterministic_by_frequency() -> None:
    stats = {
        f"T{i}": TermStats(f"T{i}", "latin", count=10 - i, files=2, spread=1, examples=())
        for i in range(5)
    }
    chosen = select_terms(stats, n_projects=12, max_per_kind=2)
    assert [t.surface for t in chosen] == ["T0", "T1"]


def test_paren_readings_require_sound_alike_and_trim_leading_words() -> None:
    s = _s("CRI（インターフェース）とSSR hydration（ハイドレーション）とvnode（ノード）。")
    got = {(r.surface, r.reading) for r in paren_readings(s)}
    assert got == {("hydration", "はいどれーしょん")}


def test_sounds_alike() -> None:
    from kotoscope_tools.bench_data.terms import sounds_alike

    assert sounds_alike("Kubernetes", "くばねてぃす")
    assert sounds_alike("Pod", "ぽっど")
    assert sounds_alike("Service", "さーびす")
    assert sounds_alike("Deployment", "でぷろいめんと")
    assert sounds_alike("ConfigMap", "こんふぃぐまっぷ")
    assert not sounds_alike("CRI", "いんたーふぇーす")
    assert not sounds_alike("RSC", "さーばこんぽーねんと")
    assert not sounds_alike("vnode", "のーど")
    assert not sounds_alike("Options API", "れんだりんぐ")


def test_sounds_alike_rejects_expansions_and_vowel_start_mismatch() -> None:
    from kotoscope_tools.bench_data.terms import sounds_alike

    assert sounds_alike("hydration", "はいどれーしょん")
    assert sounds_alike("return", "りたーん")
    assert not sounds_alike("early return", "りたーん")
    assert not sounds_alike("syscall", "しすてむこーる")
    assert not sounds_alike("cgroup", "こんとろーるぐるーぷ")
    assert sounds_alike("affinity", "あふぃにてぃ")
