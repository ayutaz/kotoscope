import json
from pathlib import Path

from kotoscope_tools.bench_data.sources import ajimee_cases, mozc_cases

TSV = """# label\tkey\tvalue\tcommand
regression\tごたんとうしゃ\tご担当者\tConversion Expected
regression\tおだい\tお題\tConversion Expected 2
regression\tusbさす\tUSB挿す\tConversion Expected
oss_issue12\tこれは\t.*誤算.*\tConversion Match
regression\tわたし\t私\tPrediction Expected
"""


def test_mozc_cases_keep_plain_conversion_expected(tmp_path: Path) -> None:
    f = tmp_path / "regression.tsv"
    f.write_text(TSV, encoding="utf-8")
    cases = mozc_cases([f], "google/mozc", "c" * 40, tmp_path)
    assert len(cases) == 1
    c = cases[0]
    assert c["input"] == "ごたんとうしゃ" and c["expected"] == ["ご担当者"]
    assert c["category"] == "general" and c["project"] is None
    assert c["source"] == "google/mozc@cccccccccccc:regression.tsv#L2"
    assert c["split"] in ("dev", "test")


def test_ajimee_cases_convert_katakana_and_keep_context(tmp_path: Path) -> None:
    items = [
        {
            "index": "7",
            "context_text": "前の文",
            "input": "セイネンシデ、",
            "expected_output": ["青年誌で、"],
        },
        {"index": "9", "context_text": "", "input": "ダイガッコウ", "expected_output": ["大学校"]},
    ]
    f = tmp_path / "evaluation_items.json"
    f.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
    cases = ajimee_cases(f, "azooKey/AJIMEE-Bench", "d" * 40, tmp_path)
    assert cases[0]["input"] == "せいねんしで、"
    assert cases[0]["left_context"] == "前の文"
    assert cases[1]["left_context"] is None
    assert cases[1]["annotation"] == "source-gold"
