from kotoscope_tools.bench_data.analyze import llm_request_surfaces
from kotoscope_tools.bench_data.terms import TermStats


def _t(surface: str, kind: str, count: int = 5, spread: int = 1) -> TermStats:
    return TermStats(surface, kind, count=count, files=3, spread=spread, examples=())


def test_llm_request_includes_selected_and_generic_non_katakana() -> None:
    selected = {"p1": [_t("Pod", "latin"), _t("コンテナ", "katakana"), _t("kubectl", "code")]}
    stats = {
        "p1": {
            "Pod": _t("Pod", "latin"),
            "API": _t("API", "acronym", spread=10),
            "ファイル": _t("ファイル", "katakana", spread=10),
            "rare": _t("rare", "latin", count=1, spread=10),
        }
    }
    got = llm_request_surfaces(selected, stats, n_projects=12)
    assert got == [("API", "acronym"), ("Pod", "latin"), ("kubectl", "code")]
