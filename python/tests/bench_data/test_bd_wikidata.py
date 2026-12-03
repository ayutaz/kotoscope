from kotoscope_tools.bench_data.wikidata import batches, build_query, parse_bindings


def test_batches() -> None:
    assert list(batches(["a", "b", "c"], 2)) == [["a", "b"], ["c"]]


def test_build_query_escapes_and_lists_labels() -> None:
    q = build_query(["Kubernetes", 'a"b'])
    assert '"Kubernetes"@en' in q
    assert '"a\\"b"@en' in q
    assert 'LANG(?ja) = "ja"' in q


def test_parse_bindings_keeps_katakana_only() -> None:
    resp = {
        "results": {
            "bindings": [
                {
                    "en": {"value": "Kubernetes"},
                    "item": {"value": "http://www.wikidata.org/entity/Q22661306"},
                    "ja": {"value": "クバネティス"},
                },
                {
                    "en": {"value": "Kubernetes"},
                    "item": {"value": "http://www.wikidata.org/entity/Q22661306"},
                    "ja": {"value": "Kubernetes"},
                },
                {
                    "en": {"value": "Docker"},
                    "item": {"value": "http://www.wikidata.org/entity/Q15206305"},
                    "ja": {"value": "ドッカー"},
                },
            ]
        }
    }
    got = parse_bindings(resp)
    assert got["Kubernetes"] == {"qids": ["Q22661306"], "readings": ["くばねてぃす"]}
    assert got["Docker"]["readings"] == ["どっかー"]
