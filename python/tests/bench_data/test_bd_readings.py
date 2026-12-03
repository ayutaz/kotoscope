from kotoscope_tools.bench_data.readings import resolve_readings


def test_katakana_terms_are_derived_from_surface() -> None:
    r = resolve_readings("コンテナ", "katakana", derived=[], llm=None, wikidata=[])
    assert r is not None
    assert r.readings == ["こんてな"] and r.annotation == "derived"


def test_derived_agreeing_with_llm_is_cross_checked() -> None:
    r = resolve_readings(
        "Kubernetes",
        "latin",
        derived=["くばねてぃす"],
        llm=["くーばねてぃす", "くばねてぃす"],
        wikidata=[],
    )
    assert r is not None
    assert r.annotation == "cross-checked"
    assert r.readings == ["くばねてぃす", "くーばねてぃす"]


def test_derived_only() -> None:
    r = resolve_readings("Pod", "latin", derived=["ぽっど"], llm=["ぽど"], wikidata=[])
    assert r is not None and r.annotation == "derived"
    assert r.readings == ["ぽっど", "ぽど"]


def test_llm_with_wikidata_is_cross_checked_otherwise_silver() -> None:
    r = resolve_readings("Docker", "latin", derived=[], llm=["どっかー"], wikidata=["どっかー"])
    assert r is not None and r.annotation == "cross-checked"
    r = resolve_readings("Vite", "latin", derived=[], llm=["ゔぃーと"], wikidata=["ばいと"])
    assert r is not None and r.annotation == "silver-llm"
    assert r.readings == ["ゔぃーと"]  # wikidata alone never adds a reading


def test_missing_or_rejected_llm_without_derived_is_dropped() -> None:
    assert resolve_readings("Feb", "latin", derived=[], llm=None, wikidata=[]) is None
    assert resolve_readings("Feb", "latin", derived=[], llm=[], wikidata=["ふぇぶ"]) is None
